use fast_image_resize::PixelType;
use half::f16;

use super::resize;
use crate::PipelineError;
use crate::hdr::GainPlane;

pub(super) fn enlarge(plane: GainPlane, dims: (u32, u32)) -> crate::PipelineResult<GainPlane> {
    let log2: Vec<f32> = plane.log2.iter().map(|v| v.to_f32()).collect();
    let (low, high) = log2
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &v| {
            (lo.min(v), hi.max(v))
        });
    let bytes = bytemuck::cast_slice::<f32, u8>(&log2).to_vec();
    let resized =
        resize(bytes, plane.width, plane.height, dims, PixelType::F32).ok_or_else(|| {
            PipelineError::Render(format!("gain enlarge to {}x{} failed", dims.0, dims.1))
        })?;
    Ok(GainPlane {
        width: dims.0,
        height: dims.1,
        log2: resized
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f16::from_f32(f32::from_ne_bytes(*b).clamp(low, high)))
            .collect(),
        headroom_stops: plane.headroom_stops,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane(width: u32, height: u32, at: impl Fn(u32) -> f32) -> GainPlane {
        GainPlane {
            width,
            height,
            log2: (0..height)
                .flat_map(|_| (0..width).map(&at))
                .map(f16::from_f32)
                .collect(),
            headroom_stops: 2.0,
        }
    }

    #[test]
    fn an_enlarged_plane_keeps_its_ramp_and_range() {
        let out = enlarge(plane(40, 30, |x| 2.0 * x as f32 / 39.0), (100, 75)).unwrap();
        assert_eq!(
            (out.width, out.height, out.log2.len(), out.headroom_stops),
            (100, 75, 100 * 75, 2.0)
        );
        let row: Vec<f32> = out.log2[..100].iter().map(|v| v.to_f32()).collect();
        assert!(row[0] < 0.05 && row[99] > 1.95, "{:?}", (row[0], row[99]));
        assert!(row.windows(2).all(|w| w[1] >= w[0] - 1e-3));
    }

    #[test]
    fn a_hard_edge_does_not_ring_outside_the_range() {
        let out = enlarge(plane(16, 4, |x| if x < 8 { 0.0 } else { 3.0 }), (64, 16)).unwrap();
        assert!(out.log2.iter().all(|v| (0.0..=3.0).contains(&v.to_f32())));
    }
}
