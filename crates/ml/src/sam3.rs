use std::path::Path;

use ort::session::SessionInputValue;
use ort::value::TensorRef;

use crate::image::{Placement, to_tensor};
use crate::instances::Instances;
use crate::model::{Fit, ModelSpec};
use crate::runtime::{
    Backend, ModelError, ModelRuntime, RuntimeMode, SessionConfig, extract_f32, ort_err,
};

mod crop;
mod phrases;

pub use crop::CropBox;
pub use phrases::{FEATURE_DIM, PROMPT_TOKENS, Phrase, PhraseTable};

pub const SAM3_EDGE: usize = 1008;
pub const SAM3_MASK_EDGE: usize = 288;
pub const SAM3_INSTANCE_GATE: f32 = 0.5;

const MAPS: [(&str, [usize; 4]); 4] = [
    ("vision_pos_enc_2", [1, 256, 72, 72]),
    ("backbone_fpn_0", [1, 256, 288, 288]),
    ("backbone_fpn_1", [1, 256, 144, 144]),
    ("backbone_fpn_2", [1, 256, 72, 72]),
];

pub struct Sam3Maps {
    maps: Vec<Vec<half::f16>>,
    width: u32,
    height: u32,
}

impl Sam3Maps {
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

pub struct Sam3Encoder {
    runtime: ModelRuntime,
}

pub struct Sam3Decoder {
    runtime: ModelRuntime,
}

impl Sam3Encoder {
    pub fn open(
        path: &Path,
        mode: RuntimeMode,
        config: &SessionConfig,
    ) -> Result<Self, ModelError> {
        Ok(Self {
            runtime: ModelRuntime::open(path, mode, config)?,
        })
    }

    pub fn backend(&self) -> Backend {
        self.runtime.backend
    }

    pub fn encode(&mut self, rgb8: &[u8], width: u32, height: u32) -> Result<Sam3Maps, ModelError> {
        if width == 0 || height == 0 || rgb8.len() != width as usize * height as usize * 3 {
            return Err(ModelError::Input(
                "rgb8 length does not match dimensions".into(),
            ));
        }
        let pixels = stretched_u8(rgb8, width, height);
        let input = self.runtime.first_input()?.name().to_string();
        let outputs = self
            .runtime
            .session
            .run(ort::inputs![
                input.as_str() => TensorRef::from_array_view(
                    ([3usize, SAM3_EDGE, SAM3_EDGE], pixels.as_slice()),
                ).map_err(ort_err)?
            ])
            .map_err(ort_err)?;
        let mut maps = Vec::with_capacity(MAPS.len());
        for (name, dims) in MAPS {
            let value = outputs
                .get(name)
                .ok_or_else(|| ModelError::Model(format!("encoder has no {name} output")))?;
            let (got, values) = extract_f32(value)?;
            check_dims(name, &got, &dims)?;
            maps.push(values.iter().map(|v| half::f16::from_f32(*v)).collect());
        }
        Ok(Sam3Maps {
            maps,
            width,
            height,
        })
    }
}

impl Sam3Decoder {
    pub fn open(
        path: &Path,
        mode: RuntimeMode,
        config: &SessionConfig,
    ) -> Result<Self, ModelError> {
        Ok(Self {
            runtime: ModelRuntime::open(path, mode, config)?,
        })
    }

    pub fn backend(&self) -> Backend {
        self.runtime.backend
    }

    pub fn decode(
        &mut self,
        maps: &Sam3Maps,
        phrase: &Phrase,
        gate: f32,
    ) -> Result<Instances, ModelError> {
        let wide: Vec<Vec<f32>> = maps
            .maps
            .iter()
            .map(|m| m.iter().map(|v| v.to_f32()).collect())
            .collect();
        let box_coords = [0f32; 4];
        let box_labels = [1i64];
        let box_masks = [true];
        let mut feeds: Vec<(&str, SessionInputValue)> = Vec::with_capacity(MAPS.len() + 5);
        for ((name, dims), values) in MAPS.iter().zip(&wide) {
            feeds.push((
                name,
                TensorRef::from_array_view((*dims, values.as_slice()))
                    .map_err(ort_err)?
                    .into(),
            ));
        }
        feeds.push((
            "language_mask",
            TensorRef::from_array_view(([1usize, PROMPT_TOKENS], phrase.mask.as_slice()))
                .map_err(ort_err)?
                .into(),
        ));
        feeds.push((
            "language_features",
            TensorRef::from_array_view((
                [PROMPT_TOKENS, 1, FEATURE_DIM],
                phrase.features.as_slice(),
            ))
            .map_err(ort_err)?
            .into(),
        ));
        feeds.push((
            "box_coords",
            TensorRef::from_array_view(([1usize, 1, 4], box_coords.as_slice()))
                .map_err(ort_err)?
                .into(),
        ));
        feeds.push((
            "box_labels",
            TensorRef::from_array_view(([1usize, 1], box_labels.as_slice()))
                .map_err(ort_err)?
                .into(),
        ));
        feeds.push((
            "box_masks",
            TensorRef::from_array_view(([1usize, 1], box_masks.as_slice()))
                .map_err(ort_err)?
                .into(),
        ));
        let outputs = self.runtime.session.run(feeds).map_err(ort_err)?;
        let output = |name: &str| -> Result<Vec<f32>, ModelError> {
            let value = outputs
                .get(name)
                .ok_or_else(|| ModelError::Model(format!("decoder has no {name} output")))?;
            Ok(extract_f32(value)?.1)
        };
        let scores = output("scores")?;
        let masks = output("masks")?;
        let planes = kept_planes(&scores, &masks, gate)?;
        Ok(Instances::new(
            planes,
            SAM3_MASK_EDGE,
            Placement::compute(Fit::Stretch, SAM3_EDGE, maps.width, maps.height),
            maps.width,
            maps.height,
        ))
    }
}

fn stretched_u8(rgb8: &[u8], width: u32, height: u32) -> Vec<u8> {
    let (planes, _) = to_tensor(rgb8, width, height, &ModelSpec::SAM3);
    planes
        .iter()
        .map(|v| v.round().clamp(0.0, 255.0) as u8)
        .collect()
}

fn check_dims(name: &str, got: &[i64], want: &[usize; 4]) -> Result<(), ModelError> {
    let matches = got.len() == want.len() && got.iter().zip(want).all(|(g, w)| *g == *w as i64);
    if matches {
        return Ok(());
    }
    Err(ModelError::Model(format!(
        "encoder output {name} is {got:?}, expected {want:?}"
    )))
}

fn kept_planes(scores: &[f32], masks: &[f32], gate: f32) -> Result<Vec<Vec<f32>>, ModelError> {
    let plane = SAM3_MASK_EDGE * SAM3_MASK_EDGE;
    if masks.len() != scores.len() * plane {
        return Err(ModelError::Model(format!(
            "decoder returned {} mask values for {} scores",
            masks.len(),
            scores.len()
        )));
    }
    Ok(scores
        .iter()
        .zip(masks.chunks_exact(plane))
        .filter(|(score, _)| **score > gate)
        .map(|(_, mask)| mask.to_vec())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLANE: usize = SAM3_MASK_EDGE * SAM3_MASK_EDGE;

    #[test]
    fn only_instances_above_the_gate_are_kept() {
        let scores = [0.9, 0.5, 0.51, 0.1];
        let masks = Vec::from_fn(4 * PLANE, |i| (i / PLANE) as f32);
        let kept = kept_planes(&scores, &masks, SAM3_INSTANCE_GATE).unwrap();
        assert_eq!(kept.len(), 2);
        assert!(kept[0].iter().all(|v| *v == 0.0));
        assert!(kept[1].iter().all(|v| *v == 2.0));
        assert!(kept_planes(&scores, &masks[..PLANE], 0.5).is_err());
    }

    #[test]
    fn the_picture_is_stretched_to_the_encoder_square_as_bytes() {
        let rgb = [10u8, 20, 30, 200, 210, 220];
        let pixels = stretched_u8(&rgb, 2, 1);
        let plane = SAM3_EDGE * SAM3_EDGE;
        assert_eq!(pixels.len(), 3 * plane);
        assert_eq!(pixels[0], 10);
        assert_eq!(pixels[plane], 20);
        assert_eq!(pixels[2 * plane + SAM3_EDGE - 1], 220);
        assert_eq!(pixels[(SAM3_EDGE - 1) * SAM3_EDGE], 10);
    }

    #[test]
    fn instance_masks_map_back_to_the_encoded_size() {
        let plane = Vec::from_fn(PLANE, |i| {
            if i % SAM3_MASK_EDGE < SAM3_MASK_EDGE / 2 {
                1.0
            } else {
                0.0
            }
        });
        let instances = Instances::new(
            vec![plane.clone()],
            SAM3_MASK_EDGE,
            Placement::compute(Fit::Stretch, SAM3_EDGE, 400, 100),
            400,
            100,
        );
        let mask = instances.to_source(&plane);
        assert_eq!((mask.width, mask.height), (400, 100));
        assert!(mask.values[10] > 0.99);
        assert!(mask.values[390] < 0.01);
    }

    #[test]
    fn decoder_dims_are_checked() {
        assert!(check_dims("a", &[1, 256, 72, 72], &[1, 256, 72, 72]).is_ok());
        assert!(check_dims("a", &[1, 256, 72], &[1, 256, 72, 72]).is_err());
        assert!(check_dims("a", &[1, 256, 72, 71], &[1, 256, 72, 72]).is_err());
    }
}
