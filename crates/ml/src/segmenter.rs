use std::path::Path;

use ort::session::SessionOutputs;
use ort::value::TensorRef;

use crate::image::{Placement, activate, mask_to_source, to_tensor};
use crate::instances::Instances;
use crate::model::{Activation, Head, Layout, ModelSpec};
use crate::panoptic::Queries;
use crate::runtime::{
    Backend, ModelError, ModelRuntime, RuntimeMode, SessionConfig, extract_f32, ort_err,
};

pub struct Mask {
    pub values: Vec<f32>,
    pub width: usize,
    pub height: usize,
}

pub struct Segmenter {
    runtime: ModelRuntime,
    spec: ModelSpec,
}

impl Segmenter {
    pub fn open(
        path: &Path,
        spec: ModelSpec,
        mode: RuntimeMode,
        config: &SessionConfig,
    ) -> Result<Self, ModelError> {
        let runtime = ModelRuntime::open(path, mode, config)?;
        Ok(Self { runtime, spec })
    }

    pub fn backend(&self) -> Backend {
        self.runtime.backend
    }

    pub fn spec(&self) -> &ModelSpec {
        &self.spec
    }

    pub fn run(&mut self, rgb8: &[u8], width: u32, height: u32) -> Result<Mask, ModelError> {
        self.run_with(rgb8, width, height, self.spec.activation)
    }

    pub fn run_with(
        &mut self,
        rgb8: &[u8],
        width: u32,
        height: u32,
        activation: Activation,
    ) -> Result<Mask, ModelError> {
        let head = self.spec.head;
        let ((plane, mw, mh), place) =
            self.infer(rgb8, width, height, |outputs, declared| match head {
                Head::Dense => dense(outputs, declared, activation),
                Head::Panoptic => panoptic(outputs, declared, activation),
            })?;
        Ok(source_mask(&plane, mw, mh, &place, width, height))
    }

    pub fn run_instances(
        &mut self,
        rgb8: &[u8],
        width: u32,
        height: u32,
        ids: &[usize],
        gate: f32,
    ) -> Result<Instances, ModelError> {
        if self.spec.head != Head::Panoptic {
            return Err(ModelError::Model("instances need a panoptic model".into()));
        }
        let ((planes, side), place) = self.infer(rgb8, width, height, |outputs, declared| {
            read_queries(outputs, declared, |queries| {
                (queries.instances(ids, gate), queries.side)
            })
        })?;
        Ok(Instances::new(planes, side, place, width, height))
    }

    fn infer<T>(
        &mut self,
        rgb8: &[u8],
        width: u32,
        height: u32,
        read: impl FnOnce(&SessionOutputs, &[(String, Vec<i64>)]) -> Result<T, ModelError>,
    ) -> Result<(T, Placement), ModelError> {
        if rgb8.len() != (width as usize) * (height as usize) * 3 {
            return Err(ModelError::Input(
                "rgb8 length does not match dimensions".into(),
            ));
        }
        let (tensor, place) = to_tensor(rgb8, width, height, &self.spec);
        let edge = self.spec.input_edge as usize;
        let shape = match self.spec.layout {
            Layout::Nchw => vec![1usize, 3, edge, edge],
            Layout::Nhwc => vec![1usize, edge, edge, 3],
        };

        let input_name = self.runtime.first_input()?.name().to_string();
        let declared: Vec<(String, Vec<i64>)> = self
            .runtime
            .session
            .outputs()
            .iter()
            .map(|o| {
                let dims = o.dtype().tensor_shape().map(|s| s.to_vec());
                (o.name().to_string(), dims.unwrap_or_default())
            })
            .collect();

        let outputs = self
            .runtime
            .session
            .run(ort::inputs![
                input_name.as_str() => TensorRef::from_array_view((shape, tensor.as_slice()))
                    .map_err(ort_err)?
            ])
            .map_err(ort_err)?;

        Ok((read(&outputs, &declared)?, place))
    }
}

fn source_mask(
    plane: &[f32],
    mw: usize,
    mh: usize,
    place: &Placement,
    width: u32,
    height: u32,
) -> Mask {
    Mask {
        values: mask_to_source(plane, mw, mh, place, width as usize, height as usize),
        width: width as usize,
        height: height as usize,
    }
}

type Plane = (Vec<f32>, usize, usize);

fn dense(
    outputs: &SessionOutputs,
    declared: &[(String, Vec<i64>)],
    activation: Activation,
) -> Result<Plane, ModelError> {
    let (name, declared_dims) = declared
        .first()
        .ok_or_else(|| ModelError::Model("declares no outputs".into()))?;
    let (runtime_dims, values) = extract_f32(&outputs[name.as_str()])?;
    let out_dims = if runtime_dims.iter().any(|d| *d > 0) {
        runtime_dims
    } else {
        declared_dims.clone()
    };
    let (mw, mh) = plane_dims(&out_dims, values.len());
    let plane = mw * mh;
    if plane == 0 {
        return Err(ModelError::Input(format!(
            "output plane is {mw}x{mh} for dims {out_dims:?}"
        )));
    }
    if values.len() < plane {
        return Err(ModelError::Input(format!(
            "output has {} values, expected at least {plane}",
            values.len()
        )));
    }
    let mut activated = activate(&values, mw, mh, activation);
    activated.truncate(plane);
    Ok((activated, mw, mh))
}

fn panoptic(
    outputs: &SessionOutputs,
    declared: &[(String, Vec<i64>)],
    activation: Activation,
) -> Result<Plane, ModelError> {
    let Activation::Classes { ids } = activation else {
        return Err(ModelError::Input("a panoptic model needs classes".into()));
    };
    read_queries(outputs, declared, |queries| {
        (queries.class_map(ids), queries.side, queries.side)
    })
}

fn read_queries<T>(
    outputs: &SessionOutputs,
    declared: &[(String, Vec<i64>)],
    read: impl FnOnce(&Queries<'_>) -> T,
) -> Result<T, ModelError> {
    let by_rank = |rank: usize| {
        declared
            .iter()
            .find(|(_, dims)| dims.len() == rank)
            .ok_or_else(|| ModelError::Model(format!("no rank-{rank} output")))
    };
    let (class_dims, class_logits) = extract_f32(&outputs[by_rank(3)?.0.as_str()])?;
    let (mask_dims, mask_logits) = extract_f32(&outputs[by_rank(4)?.0.as_str()])?;
    let shapes = || {
        ModelError::Model(format!(
            "panoptic outputs are {class_dims:?} and {mask_dims:?}"
        ))
    };
    let (&[_, queries, classes], &[_, mask_queries, h, w]) = (&class_dims[..], &mask_dims[..])
    else {
        return Err(shapes());
    };
    if classes < 2 || queries < 1 || queries != mask_queries || h < 1 || h != w {
        return Err(shapes());
    }
    let queries = Queries {
        class_logits: &class_logits,
        classes: classes as usize,
        mask_logits: &mask_logits,
        side: w as usize,
    };
    Ok(read(&queries))
}

fn plane_dims(dims: &[i64], len: usize) -> (usize, usize) {
    if dims.len() >= 2 {
        let h = dims[dims.len() - 2];
        let w = dims[dims.len() - 1];
        if h > 0 && w > 0 {
            return (w as usize, h as usize);
        }
    }
    if dims.len() >= 3 {
        let classes = dims[dims.len() - 3];
        if classes > 0 && len.is_multiple_of(classes as usize) {
            let plane = len / (classes as usize);
            let edge = (plane as f64).sqrt() as usize;
            if edge * edge == plane {
                return (edge, edge);
            }
        }
    }
    let edge = (len as f64).sqrt() as usize;
    (edge, edge)
}

pub fn placement_for(spec: &ModelSpec, width: u32, height: u32) -> Placement {
    Placement::compute(spec.fit, spec.input_edge as usize, width, height)
}

#[cfg(test)]
mod tests {
    use super::plane_dims;

    #[test]
    fn static_dims_win() {
        assert_eq!(plane_dims(&[1, 1, 96, 128], 12288), (128, 96));
    }

    #[test]
    fn dynamic_edges_fall_back_to_the_class_count() {
        let len = 150 * 128 * 128;
        assert_eq!(plane_dims(&[1, 150, -1, -1], len), (128, 128));
        assert_eq!(plane_dims(&[1, 150, 0, 0], len), (128, 128));
    }

    #[test]
    fn single_plane_still_uses_the_square_root() {
        assert_eq!(plane_dims(&[1, 1, -1, -1], 64), (8, 8));
        assert_eq!(plane_dims(&[], 64), (8, 8));
    }
}
