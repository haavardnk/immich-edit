use half::f16;
use rayon::prelude::*;

use super::GainPlane;
use crate::edits::Edits;
use crate::frame::FrameMeta;
use crate::geom::display_uv_to_mask_uv;

mod edit_space;
#[cfg(test)]
mod tests;

use edit_space::EditSpacePlane;

pub(crate) fn follow_source(plane: &mut GainPlane, meta: &FrameMeta, edits: &Edits) {
    let Some(source) = meta.source_hdr.as_ref() else {
        return;
    };
    let Some(gain) = source.gain.as_deref() else {
        return;
    };
    let weight = source_weight(plane.headroom_stops, source.headroom_stops);
    let (w, h) = (plane.width as usize, plane.height as usize);
    if weight <= 0.0 || w == 0 || h == 0 || gain.log2.is_empty() {
        return;
    }
    let oriented = oriented_dims(meta);
    let edit_space = EditSpacePlane::new(gain, meta.orientation, oriented, edits);
    let transform = crate::sensor_sample::geometry_transform(edits, oriented.0, oriented.1);
    let limit = plane.headroom_stops;
    plane
        .log2
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row)| {
            let v = (y as f32 + 0.5) / h as f32;
            for (x, out) in row.iter_mut().enumerate() {
                let uv = [(x as f32 + 0.5) / w as f32, v];
                let uv = transform
                    .as_ref()
                    .map_or(uv, |t| display_uv_to_mask_uv(t, uv));
                let total = out.to_f32() + edit_space.sample(uv) * weight;
                *out = f16::from_f32(total.min(limit));
            }
        });
}

fn source_weight(limit_stops: f32, file_stops: f32) -> f32 {
    if file_stops > 0.0 {
        (limit_stops / file_stops).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn oriented_dims(meta: &FrameMeta) -> (u32, u32) {
    let (w, h) = (meta.width as u32, meta.height as u32);
    if meta.orientation.0 { (h, w) } else { (w, h) }
}
