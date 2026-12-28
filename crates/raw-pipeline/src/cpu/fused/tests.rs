use super::{CpuFusedOp, FusedSegment, apply_one, apply_segment};
use crate::color::identity_3x3;
use crate::edits::Edits;
use crate::ops::Op;
use crate::ops::tone_regions::ShadowsGuide;
use crate::ops::{LinearImage, OpContext, OpScratch, RenderContext, color_matrix};
use std::sync::Arc;

const W: usize = 131;
const H: usize = 3;

fn pixels() -> Vec<f32> {
    let mut state = 0x9e37_79b9u32;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / (1u32 << 24) as f32 * 1.4
    };
    (0..W * H)
        .flat_map(|p| match p % 11 {
            0 => [0.0, 0.0, 0.0],
            1 => [0.4, 0.4, 0.4],
            2 => [-0.02, 0.1, 0.3],
            3 => [2.5, 1.8, 3.0],
            _ => [next(), next(), next()],
        })
        .collect()
}

fn plane(len: usize, scale: f32) -> Vec<f32> {
    Vec::from_fn(len, |i| 0.05 + scale * ((i * 37 % 101) as f32 / 101.0))
}

fn ops() -> Vec<CpuFusedOp> {
    let n = W * H;
    vec![
        CpuFusedOp::WhiteBalance {
            coeffs: [2.1, 1.0, 1.45],
        },
        CpuFusedOp::ColorMatrix {
            m: [
                [1.85, -0.65, -0.2],
                [-0.2, 1.45, -0.25],
                [0.02, -0.45, 1.43],
            ],
        },
        CpuFusedOp::Exposure { factor: 1.32 },
        CpuFusedOp::Brightness { amount: 0.3 },
        CpuFusedOp::Contrast { s: 1.4 },
        CpuFusedOp::Saturation { factor: 1.15 },
        CpuFusedOp::Vibrance { amount: 0.25 },
        CpuFusedOp::ToneRegions {
            hl: -0.3,
            sh: 0.25,
            bk: 0.1,
            wh: -0.15,
            shadows: Some(Arc::new(ShadowsGuide {
                blur: plane(n, 0.6),
                source: plane(n, 0.8),
            })),
        },
        CpuFusedOp::ToneRegions {
            hl: 0.2,
            sh: -0.2,
            bk: -0.1,
            wh: 0.1,
            shadows: None,
        },
        CpuFusedOp::Hsl {
            hue_shifts: [10.0, -5.0, 0.0, 8.0, -12.0, 4.0, 0.0, 6.0],
            sat_gains: [0.2, -0.1, 0.0, 0.3, 0.1, -0.2, 0.0, 0.15],
            lum_gains: [-0.1, 0.05, 0.0, 0.1, -0.05, 0.2, 0.0, -0.1],
        },
        CpuFusedOp::ColorGrade {
            regions: [
                [0.02, -0.01, 0.03],
                [0.0, 0.01, -0.02],
                [-0.01, 0.02, 0.01],
                [0.01, 0.0, 0.0],
            ],
            balance: 0.1,
            blend: 0.5,
        },
        CpuFusedOp::Presence {
            texture: 0.2,
            clarity: 0.15,
            exposure: 0.4,
            texture_blur: Some(Arc::new(plane(n, 0.7))),
            clarity_guide: Some(Arc::new(plane(2 * n, 0.5))),
        },
        CpuFusedOp::Bw {
            mix: [0.2, -0.1, 0.3, 0.0, -0.2, 0.1],
            shadow_tint: [0.02, 0.0, -0.01],
            highlight_tint: [-0.01, 0.01, 0.02],
            balance: 0.1,
        },
    ]
}

fn assert_rows_match_pixels(label: &str, ops: &[CpuFusedOp]) {
    let mut rows = LinearImage::new(pixels(), W, H);
    apply_segment(&mut rows, &FusedSegment { ops: ops.to_vec() });
    let mut expected = pixels();
    for (i, px) in expected.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let [r, g, b] = px;
        for op in ops {
            apply_one(op, i, r, g, b);
        }
    }
    for (i, (got, want)) in rows.rgb.iter().zip(&expected).enumerate() {
        assert!(want.is_finite(), "{label}: value {i} is {want}");
        assert_eq!(
            got.to_bits(),
            want.to_bits(),
            "{label}: value {i}: {got} != {want}"
        );
    }
}

#[test]
fn row_kernel_matches_per_pixel_ops_bit_for_bit() {
    let ops = ops();
    for (k, op) in ops.iter().enumerate() {
        assert_rows_match_pixels(&format!("op {k}"), std::slice::from_ref(op));
    }
    assert_rows_match_pixels("chain", &ops);
}

#[test]
fn fused_skips_color_matrix_when_not_raw() {
    let ctx = OpContext {
        render: RenderContext {
            wb_coeffs: [1.0, 1.0, 1.0, 1.0],
            cam_to_srgb: identity_3x3(),
            file_gain: 1.0,
            is_raw: false,
            capture_sigma: None,
            preview_mode: crate::frame::PreviewMode::None,
            roi: None,
            white: crate::color::SceneWhite::Display,
            dcp: None,
            output_scale: 1.0,
        },
        scratch: OpScratch::default(),
    };
    let edits = Edits::default();
    if color_matrix::ColorMatrixOp
        .cpu_fused(&edits, &ctx)
        .is_some()
    {
        panic!("expected None when not raw");
    }
}
