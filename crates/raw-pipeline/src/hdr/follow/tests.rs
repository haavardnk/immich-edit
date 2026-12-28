use std::sync::Arc;

use half::f16;

use super::follow_source;
use crate::edits::{CropRect, Edits, RetouchMode, RetouchStroke, Vec2f};
use crate::frame::{FrameMeta, OrientFlips};
use crate::hdr::{GainPlane, SourceGain, SourceHdr, SourceHdrKind};
use crate::sensor_sample::sensor_to_oriented_uv;

const W: usize = 64;
const H: usize = 32;
const PEAK: f32 = 2.0;

fn ramp() -> SourceGain {
    SourceGain {
        width: W as u32,
        height: H as u32,
        log2: (0..W * H)
            .map(|i| f16::from_f32(PEAK * ((i % W) as f32 + 0.5) / W as f32))
            .collect(),
    }
}

fn meta(orientation: OrientFlips, gain: Option<SourceGain>) -> FrameMeta {
    let (width, height) = (W * 4, H * 4);
    FrameMeta {
        width,
        height,
        wb_coeffs: [1.0; 4],
        xyz_to_cam: [[0.0; 3]; 4],
        color_matrices: Vec::new(),
        orientation,
        is_raw: false,
        capture_sigma: None,
        baseline_ev: 0.0,
        model: String::new(),
        source_hdr: Some(SourceHdr {
            kind: SourceHdrKind::GainMap,
            headroom_stops: PEAK,
            gain: gain.map(Arc::new),
        }),
    }
}

fn plane(width: u32, height: u32, headroom_stops: f32) -> GainPlane {
    GainPlane {
        width,
        height,
        log2: vec![f16::ZERO; (width * height) as usize],
        headroom_stops,
    }
}

fn followed(meta: &FrameMeta, edits: &Edits, dims: (u32, u32), limit: f32) -> GainPlane {
    let mut out = plane(dims.0, dims.1, limit);
    follow_source(&mut out, meta, edits);
    out
}

fn at(plane: &GainPlane, x: usize, y: usize) -> f32 {
    plane.log2[y * plane.width as usize + x].to_f32()
}

#[test]
fn an_unedited_photo_takes_the_file_gain() {
    let out = followed(
        &meta((false, false, false), Some(ramp())),
        &Edits::default(),
        (W as u32, H as u32),
        PEAK,
    );
    for x in [0, W / 2, W - 1] {
        let want = PEAK * (x as f32 + 0.5) / W as f32;
        assert!((at(&out, x, H / 2) - want).abs() < 0.01, "x {x}");
    }
}

#[test]
fn a_lower_limit_scales_the_file_gain_and_caps_the_sum() {
    let mut out = plane(W as u32, H as u32, 1.0);
    out.log2.iter_mut().for_each(|v| *v = f16::from_f32(0.75));
    follow_source(
        &mut out,
        &meta((false, false, false), Some(ramp())),
        &Edits::default(),
    );
    let left = at(&out, 0, 0);
    assert!(
        (left - (0.75 + 0.5 * PEAK * 0.5 / W as f32)).abs() < 0.01,
        "{left}"
    );
    assert_eq!(at(&out, W - 1, 0), 1.0);
}

#[test]
fn a_crop_keeps_the_file_gain_under_its_pixels() {
    let mut edits = Edits::default();
    edits.geometry.crop = Some(CropRect {
        x: 0.5,
        y: 0.0,
        w: 0.5,
        h: 1.0,
    });
    let out = followed(
        &meta((false, false, false), Some(ramp())),
        &edits,
        (16, 16),
        PEAK,
    );
    assert!(at(&out, 0, 8) > PEAK * 0.49 && at(&out, 0, 8) < PEAK * 0.56);
    assert!(at(&out, 15, 8) > PEAK * 0.95);
}

#[test]
fn a_quarter_turn_moves_the_ramp_to_the_vertical() {
    let mut edits = Edits::default();
    edits.geometry.rotate = 90;
    let out = followed(
        &meta((false, false, false), Some(ramp())),
        &edits,
        (H as u32, W as u32),
        PEAK,
    );
    let top = at(&out, H / 2, 0);
    let bottom = at(&out, H / 2, W - 1);
    assert!((top - bottom).abs() > PEAK * 0.9, "{top} {bottom}");
    assert!((at(&out, 0, W / 2) - at(&out, H - 1, W / 2)).abs() < 0.01);
}

#[test]
fn every_exif_orientation_reads_the_gain_under_the_same_pixel() {
    for bits in 0..8u8 {
        let orientation = (bits & 4 != 0, bits & 2 != 0, bits & 1 != 0);
        let frame = meta(orientation, Some(ramp()));
        let dims = if orientation.0 {
            (H as u32, W as u32)
        } else {
            (W as u32, H as u32)
        };
        let out = followed(&frame, &Edits::default(), dims, PEAK);
        for (sx, sy) in [(3usize, 5usize), (W - 7, 2), (W / 2, H - 3)] {
            let (u, v) = sensor_to_oriented_uv(sx as f32 + 0.5, sy as f32 + 0.5, W, H, orientation);
            let (ox, oy) = ((u * dims.0 as f32) as usize, (v * dims.1 as f32) as usize);
            let want = PEAK * (sx as f32 + 0.5) / W as f32;
            let got = at(&out, ox, oy);
            assert!(
                (got - want).abs() < 0.04,
                "{orientation:?} ({sx},{sy}): {got} != {want}"
            );
        }
    }
}

#[test]
fn a_clone_stroke_carries_the_gain_of_its_source() {
    let mut edits = Edits::default();
    edits.retouch.push(RetouchStroke {
        id: "s".into(),
        mode: RetouchMode::Clone,
        points: vec![Vec2f { x: 0.1, y: 0.5 }],
        radius: 0.2,
        hardness: 1.0,
        opacity: 1.0,
        source: Vec2f { x: 0.9, y: 0.5 },
        enabled: true,
    });
    let out = followed(
        &meta((false, false, false), Some(ramp())),
        &edits,
        (W as u32, H as u32),
        PEAK,
    );
    assert!(
        at(&out, W / 10, H / 2) > PEAK * 0.8,
        "{}",
        at(&out, W / 10, H / 2)
    );
    assert!(at(&out, W / 2, H / 2) < PEAK * 0.6);
}

#[test]
fn a_heal_stroke_blends_the_gain_into_its_surroundings() {
    let mut edits = Edits::default();
    edits.retouch.push(RetouchStroke {
        id: "s".into(),
        mode: RetouchMode::Heal,
        points: vec![Vec2f { x: 0.3, y: 0.5 }],
        radius: 0.1,
        hardness: 1.0,
        opacity: 1.0,
        source: Vec2f { x: 0.8, y: 0.5 },
        enabled: true,
    });
    let out = followed(
        &meta((false, false, false), Some(ramp())),
        &edits,
        (W as u32, H as u32),
        PEAK,
    );
    let healed = at(&out, (W as f32 * 0.3) as usize, H / 2);
    assert!((healed - PEAK * 0.3).abs() < 0.15, "{healed}");
}

#[test]
fn files_without_a_gain_map_leave_the_plane_alone() {
    let out = followed(
        &meta((false, false, false), None),
        &Edits::default(),
        (8, 8),
        PEAK,
    );
    assert!(out.log2.iter().all(|v| v.to_f32() == 0.0));
}
