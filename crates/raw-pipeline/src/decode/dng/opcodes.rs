use super::gain::{GainMap, MapArea, VignetteRadial};
use crate::geom::dng_warp::{DngWarp, WarpPlane};
use rawler::dng::opcodes;

const MAX_COEFFICIENT: f64 = 1e3;

fn bounded(values: &[f64]) -> bool {
    values.iter().all(|v| v.abs() <= MAX_COEFFICIENT)
}

pub(super) fn warp(op: &opcodes::WarpRectilinear) -> Option<DngWarp> {
    let planes: Vec<WarpPlane> = op.coeffs.iter().map(warp_plane).collect::<Option<_>>()?;
    let planes = match planes[..] {
        [shared] => [shared; 3],
        [r, g, b] => [r, g, b],
        _ => return None,
    };
    Some(DngWarp {
        planes,
        center: [op.c_x, op.c_y].map(|v| v as f32),
    })
}

fn warp_plane(coeffs: &opcodes::WarpRectilinearCoeffs) -> Option<WarpPlane> {
    let radial = [coeffs.k_r0, coeffs.k_r1, coeffs.k_r2, coeffs.k_r3];
    let tangential = [coeffs.k_t0, coeffs.k_t1];
    (bounded(&radial) && bounded(&tangential)).then(|| WarpPlane {
        radial: radial.map(|v| v as f32),
        tangential: tangential.map(|v| v as f32),
    })
}

pub(super) fn vignette(op: &opcodes::FixVignetteRadial) -> Option<VignetteRadial> {
    bounded(&op.k).then_some(VignetteRadial {
        k: op.k,
        center: [op.c_x, op.c_y],
    })
}

pub(super) fn gain_map(op: &opcodes::GainMap) -> Option<GainMap> {
    let area = &op.area;
    let covers_pixels = area.bottom > area.top && area.right > area.left;
    let gains_in_range = op
        .gain_map
        .iter()
        .all(|gain| (0.0..=MAX_COEFFICIENT as f32).contains(gain));
    (covers_pixels && gains_in_range).then(|| GainMap {
        area: MapArea {
            top: area.top,
            left: area.left,
            bottom: area.bottom,
            right: area.right,
        },
        plane: area.plane,
        planes: area.planes,
        pitch: [area.row_pitch, area.col_pitch],
        points: [op.map_points_v, op.map_points_h].map(|n| n as usize),
        spacing: [op.map_spacing_v, op.map_spacing_h],
        origin: [op.map_origin_v, op.map_origin_h],
        map_planes: op.map_planes as usize,
        gains: op.gain_map.clone(),
    })
}

#[cfg(test)]
mod tests;
