use super::*;
use crate::color::{Calibration, CameraWhite, inverse_3x3, mat3_vec};
use crate::edits::{CropRect, GeometryEdits};
use crate::frame::{FrameId, FrameMeta};
use crate::geom::dng_warp::{DngWarp, EmbeddedLens, WarpPlane};

fn make_frame(w: usize, h: usize, rgb: [f32; 3]) -> RawFrame {
    make_frame_with(w, h, |_, _| rgb)
}

fn make_frame_with<F: Fn(usize, usize) -> [f32; 3]>(w: usize, h: usize, f: F) -> RawFrame {
    let mut data = Vec::with_capacity(w * h * 3);
    for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
        data.extend_from_slice(&f(x, y));
    }
    RawFrame {
        meta: FrameMeta {
            width: w,
            height: h,
            wb_coeffs: [1.0, 1.0, 1.0, 1.0],
            xyz_to_cam: [[0.0; 3]; 4],
            color_matrices: Vec::new(),
            orientation: (false, false, false),
            is_raw: false,
            capture_sigma: None,
            baseline_ev: 0.0,
            model: String::new(),
            source_hdr: None,
        },
        cfa_pattern: String::new(),
        bps: 16,
        data,
        cpp: 3,
        exif: None,
        embedded_lens: Default::default(),
        id: FrameId::fresh(),
    }
}

const XTRANS: &str = "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG";

fn make_mosaic_with<F: Fn(usize, usize) -> [f32; 3]>(
    w: usize,
    h: usize,
    cfa: &str,
    f: F,
) -> RawFrame {
    let dim = if cfa.len() == 4 { 2 } else { 6 };
    let channel = |x: usize, y: usize| match cfa.as_bytes()[(y % dim) * dim + x % dim] {
        b'R' => 0,
        b'B' => 2,
        _ => 1,
    };
    let mut frame = make_frame(w, h, [0.0; 3]);
    frame.data = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| f(x, y)[channel(x, y)])
        .collect();
    frame.cpp = 1;
    frame.cfa_pattern = cfa.to_string();
    frame
}

fn neutralised(rgb: [f32; 3], wb: WhiteBalance) -> [f32; 3] {
    neutralised_by(&SceneWhite::Display, rgb, wb)
}

fn neutralised_by(white: &SceneWhite, rgb: [f32; 3], wb: WhiteBalance) -> [f32; 3] {
    mat3_vec(&white.user_matrix(&wb), rgb)
}

fn spread(rgb: [f32; 3]) -> f32 {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    (max - min) / max.max(1e-6)
}

fn noise(x: usize, y: usize, channel: usize) -> f32 {
    let h = (x * 73_856_093) ^ (y * 19_349_663) ^ (channel * 83_492_791);
    (h % 1000) as f32 / 1000.0 - 0.5
}

fn relative_temp(wb: WhiteBalance) -> f64 {
    match wb {
        WhiteBalance::Relative { temp, .. } => temp,
        WhiteBalance::Absolute { .. } => panic!("display frames solve relative, got {wb:?}"),
    }
}

#[test]
fn neutral_sample_solves_to_no_correction() {
    let wb = solve_neutral(&SceneWhite::Display, [0.4, 0.4, 0.4]).expect("neutral grey solves");
    assert!(wb.is_as_shot(), "{wb:?}");
}

#[test]
fn solved_pair_neutralises_the_sample() {
    for rgb in [
        [0.50, 0.40, 0.25],
        [0.20, 0.30, 0.45],
        [0.35, 0.40, 0.35],
        [0.06, 0.05, 0.04],
    ] {
        let wb = solve_neutral(&SceneWhite::Display, rgb).expect("cast solves");
        let out = neutralised(rgb, wb);
        assert!(
            spread(out) < 0.03,
            "rgb {rgb:?} -> {wb:?} left spread {}",
            spread(out)
        );
    }
}

#[test]
fn camera_white_solves_to_kelvin_beyond_the_relative_range() {
    let camera = SceneWhite::Camera(CameraWhite::new(
        Calibration {
            cct: 6504.0,
            xyz_to_cam: [
                [0.6722, -0.0635, -0.0963],
                [-0.4287, 1.2460, 0.2028],
                [-0.0908, 0.2162, 0.5668],
            ],
            forward: None,
        },
        None,
        None,
        [2.0, 1.0, 1.5, 1.0],
    ));
    let as_shot = camera.as_shot();
    let shade = WhiteBalance::Absolute {
        kelvin: 20000.0,
        tint: 6.0,
    };
    let undo = inverse_3x3(camera.user_matrix(&shade)).expect("invertible");
    let cast = mat3_vec(&undo, [0.4; 3]);
    let wb = solve_neutral(&camera, cast).expect("camera cast solves");
    let WhiteBalance::Absolute { kelvin, tint } = wb else {
        panic!("camera frames solve absolute, got {wb:?}");
    };
    assert!(
        kelvin > as_shot.shifted(100.0, 0.0).kelvin,
        "{as_shot:?} must not reach the target with relative edits"
    );
    assert!(
        kelvin.fract() == 0.0 && (kelvin - 20000.0).abs() <= 200.0 && (tint - 6.0).abs() <= 1.0,
        "{wb:?}"
    );
    let left = spread(neutralised_by(&camera, cast, wb));
    assert!(left < 0.03, "{wb:?} left spread {left}");
}

#[test]
fn display_frames_report_a_rounded_d65_as_shot() {
    let white = as_shot_white(&make_frame(4, 4, [0.5; 3]).meta, &Edits::default(), None);
    assert!(
        !white.raw && (white.kelvin - 6504.0).abs() <= 1.0 && white.tint == 10.0,
        "{white:?}"
    );
}

#[test]
fn warm_cast_cools_and_blue_cast_warms() {
    let warm =
        relative_temp(solve_neutral(&SceneWhite::Display, [0.6, 0.45, 0.3]).expect("warm solves"));
    let cool =
        relative_temp(solve_neutral(&SceneWhite::Display, [0.3, 0.45, 0.6]).expect("cool solves"));
    assert!(
        warm < 0.0,
        "warm sample should lower temperature, got {warm}"
    );
    assert!(
        cool > 0.0,
        "cool sample should raise temperature, got {cool}"
    );
}

#[test]
fn black_and_non_finite_samples_do_not_solve() {
    assert!(solve_neutral(&SceneWhite::Display, [0.0, 0.0, 0.0]).is_none());
    assert!(solve_neutral(&SceneWhite::Display, [0.4, f32::NAN, 0.4]).is_none());
}

#[test]
fn sampling_a_patch_neutralises_that_patch() {
    let cast = [0.55, 0.40, 0.28];
    let frame = make_frame_with(64, 64, |x, _| if x < 32 { cast } else { [0.1, 0.4, 0.1] });
    let wb =
        sample_white_balance(&frame, &Edits::default(), None, 0.15, 0.5).expect("patch solves");
    assert!(spread(neutralised(cast, wb)) < 0.03);
}

#[test]
fn sampling_outside_the_frame_returns_none() {
    let frame = make_frame(16, 16, [0.4, 0.4, 0.4]);
    assert!(sample_white_balance(&frame, &Edits::default(), None, 1.4, 0.5).is_none());
}

#[test]
fn noisy_shadows_and_clipped_highlights_do_not_solve() {
    let noisy_shadow = make_frame_with(64, 64, |x, y| {
        [0, 1, 2].map(|ch| 0.004 + 0.007 * noise(x, y, ch))
    });
    let clipped_red = make_frame(64, 64, [0.96, 0.7, 0.5]);
    for frame in [noisy_shadow, clipped_red] {
        assert!(sample_white_balance(&frame, &Edits::default(), None, 0.25, 0.25).is_none());
    }
}

#[test]
fn textured_patch_with_steady_colour_still_solves() {
    let cast = [0.5, 0.4, 0.3];
    let frame = make_frame_with(64, 64, |x, y| {
        let scale = 0.4 + 0.6 * ((x * 3 + y * 5) % 7) as f32 / 7.0;
        cast.map(|c| c * scale)
    });
    let wb =
        sample_white_balance(&frame, &Edits::default(), None, 0.25, 0.25).expect("texture solves");
    assert!(spread(neutralised(cast, wb)) < 0.03);
}

#[test]
fn sample_uses_display_coordinates_after_crop() {
    let cast = [0.55, 0.40, 0.28];
    let frame = make_frame_with(64, 64, |x, _| if x < 32 { [0.1, 0.4, 0.1] } else { cast });
    let edits = Edits {
        geometry: GeometryEdits {
            crop: Some(CropRect {
                x: 0.5,
                y: 0.0,
                w: 0.5,
                h: 1.0,
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    let wb = sample_white_balance(&frame, &edits, None, 0.5, 0.5).expect("cropped patch solves");
    assert!(spread(neutralised(cast, wb)) < 0.03);
}

#[test]
fn sample_follows_the_embedded_dng_warp() {
    let cast = [0.55, 0.40, 0.28];
    let mut frame = make_frame_with(128, 64, |x, _| {
        if (24..56).contains(&x) {
            cast
        } else {
            [0.1, 0.4, 0.1]
        }
    });
    let plain = sample_white_balance(&frame, &Edits::default(), None, 0.1, 0.5).expect("solves");
    assert!(spread(neutralised(cast, plain)) > 0.03);
    let zoom = WarpPlane {
        radial: [0.5, 0.0, 0.0, 0.0],
        tangential: [0.0, 0.0],
    };
    frame.embedded_lens = EmbeddedLens::Warp(DngWarp {
        planes: [zoom; 3],
        center: [0.5, 0.5],
    });
    let warped = sample_white_balance(&frame, &Edits::default(), None, 0.1, 0.5).expect("solves");
    assert!(spread(neutralised(cast, warped)) < 0.03);
}

#[test]
fn sampling_a_mosaic_patch_neutralises_that_patch() {
    let cast = [0.55, 0.40, 0.28];
    for cfa in ["RGGB", "GBRG", XTRANS] {
        let frame = make_mosaic_with(
            96,
            96,
            cfa,
            |x, _| {
                if x < 48 { cast } else { [0.1, 0.4, 0.1] }
            },
        );
        for (u, v) in [(0.2, 0.5), (0.0, 1.0), (0.3, 0.0)] {
            let wb = sample_white_balance(&frame, &Edits::default(), None, u, v)
                .unwrap_or_else(|| panic!("{cfa} patch at ({u}, {v}) solves"));
            let left = spread(neutralised(cast, wb));
            assert!(left < 0.03, "{cfa} at ({u}, {v}) left spread {left}");
        }
    }
}

#[test]
fn clipped_or_mixed_mosaic_samples_do_not_solve() {
    for cfa in ["RGGB", XTRANS] {
        let clipped = make_mosaic_with(96, 96, cfa, |_, _| [0.96, 0.7, 0.5]);
        let edge = make_mosaic_with(96, 96, cfa, |x, _| {
            if x < 48 {
                [0.55, 0.40, 0.28]
            } else {
                [0.1, 0.4, 0.1]
            }
        });
        assert!(sample_white_balance(&clipped, &Edits::default(), None, 0.25, 0.25).is_none());
        assert!(sample_white_balance(&edge, &Edits::default(), None, 0.5, 0.5).is_none());
    }
}

fn area(u: f32, v: f32, w: f32, h: f32) -> SampleArea {
    SampleArea { u, v, w, h }
}

#[test]
fn area_sample_neutralises_the_box() {
    let cast = [0.55, 0.40, 0.28];
    let split = |x: usize, _: usize| if x < 48 { cast } else { [0.1, 0.4, 0.1] };
    for (name, frame) in [
        ("RGB", make_frame_with(96, 96, split)),
        ("RGGB", make_mosaic_with(96, 96, "RGGB", split)),
        ("X-Trans", make_mosaic_with(96, 96, XTRANS, split)),
    ] {
        let wb =
            sample_white_balance_area(&frame, &Edits::default(), None, area(0.05, 0.1, 0.4, 0.8))
                .unwrap_or_else(|| panic!("{name} box solves"));
        let left = spread(neutralised(cast, wb));
        assert!(left < 0.03, "{name} left spread {left}");
    }
}

#[test]
fn area_sample_keeps_cfa_phase_at_partial_edge_blocks() {
    let cast = [0.55, 0.40, 0.28];
    for (cfa, w, h) in [("RGGB", 97, 99), (XTRANS, 98, 100)] {
        let frame = make_mosaic_with(w, h, cfa, |_, _| cast);
        let wb =
            sample_white_balance_area(&frame, &Edits::default(), None, area(0.9, 0.9, 0.1, 0.1))
                .unwrap_or_else(|| panic!("{cfa} {w}x{h} edge box solves"));
        let left = spread(neutralised(cast, wb));
        assert!(left < 0.03, "{cfa} {w}x{h} left spread {left}");
    }
}

#[test]
fn area_sample_solves_a_box_the_point_picker_rejects_as_mixed() {
    let warm = [0.55, 0.40, 0.28];
    let cool = [0.30, 0.40, 0.50];
    let mean = [0.425, 0.40, 0.39];
    for cfa in ["RGGB", XTRANS] {
        let frame = make_mosaic_with(96, 96, cfa, |x, _| if x < 48 { warm } else { cool });
        assert!(sample_white_balance(&frame, &Edits::default(), None, 0.5, 0.5).is_none());
        let wb =
            sample_white_balance_area(&frame, &Edits::default(), None, area(0.25, 0.25, 0.5, 0.5))
                .unwrap_or_else(|| panic!("{cfa} mixed box solves"));
        let left = spread(neutralised(mean, wb));
        assert!(left < 0.03, "{cfa} left spread {left}");
    }
}

#[test]
fn area_sample_skips_clipped_samples_until_most_are_clipped() {
    let cast = [0.55, 0.40, 0.28];
    for (clipped_rows, solves) in [(30, true), (70, false)] {
        let frame = make_frame_with(96, 96, |_, y| {
            if y < clipped_rows {
                [0.97, 0.8, 0.6]
            } else {
                cast
            }
        });
        let wb =
            sample_white_balance_area(&frame, &Edits::default(), None, area(0.0, 0.0, 1.0, 1.0));
        assert_eq!(wb.is_some(), solves, "{clipped_rows} clipped rows: {wb:?}");
        if let Some(wb) = wb {
            assert!(spread(neutralised(cast, wb)) < 0.03, "{wb:?}");
        }
    }
}

#[test]
fn auto_white_balance_neutralises_grey_amid_colour() {
    let target = WhiteBalance::Relative {
        temp: 15.0,
        tint: 0.0,
    };
    let undo = inverse_3x3(SceneWhite::Display.user_matrix(&target)).expect("invertible");
    let grey = mat3_vec(&undo, [0.4; 3]);
    for highlight in [false, true] {
        let frame = make_frame_with(64, 64, |x, y| match (x, y) {
            _ if highlight && x < 16 && y < 16 => [2.0; 3],
            _ if x < 32 => grey,
            _ => [0.1, 0.4, 0.1],
        });
        let wb = auto_white_balance(&frame, &Edits::default(), None).expect("grey patch solves");
        let temp = relative_temp(wb);
        assert!((temp - 15.0).abs() <= 6.0, "highlight {highlight}: {wb:?}");
    }
}

#[test]
fn auto_white_balance_keeps_a_scene_without_neutrals_as_shot() {
    let frame = make_frame_with(64, 64, |x, _| {
        if x < 32 {
            [0.6, 0.3, 0.08]
        } else {
            [0.1, 0.4, 0.1]
        }
    });
    let wb = auto_white_balance(&frame, &Edits::default(), None).expect("colour scene solves");
    assert!(wb.is_as_shot(), "{wb:?}");
}

#[test]
fn auto_white_balance_on_black_frame_returns_none() {
    let frame = make_frame(32, 32, [0.0, 0.0, 0.0]);
    assert!(auto_white_balance(&frame, &Edits::default(), None).is_none());
}
