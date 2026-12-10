use super::dcp::*;
use super::hsv::*;
use super::matrix::*;
use super::output_space::{ADOBE_RGB_GAMMA, PROPHOTO_GAMMA};
use crate::dcp::{HsvEncoding, HueSatMap, ToneCurve};
use crate::frame::OutputColorSpace;

const WIDE_SPACES: [OutputColorSpace; 3] = [
    OutputColorSpace::DisplayP3,
    OutputColorSpace::AdobeRgb,
    OutputColorSpace::ProPhoto,
];

#[test]
fn output_space_roundtrip_is_identity() {
    for space in OutputColorSpace::ALL {
        for c in [[0.2, 0.5, 0.8], [1.0, 0.0, 0.0], [0.3, 0.9, 0.1]] {
            let back = space.to_srgb_linear(space.from_srgb_linear(c));
            for i in 0..3 {
                assert!(
                    (back[i] - c[i]).abs() < 1e-5,
                    "{space:?} drift at {i}: {back:?}"
                );
            }
        }
    }
}

#[test]
fn output_spaces_keep_white_neutral() {
    for space in OutputColorSpace::ALL {
        let white = space.from_srgb_linear([1.0, 1.0, 1.0]);
        assert!(
            white.iter().all(|v| (v - 1.0).abs() < 1e-5),
            "{space:?} {white:?}"
        );
    }
}

#[test]
fn srgb_primaries_land_inside_every_wide_space() {
    for space in WIDE_SPACES {
        for primary in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            let c = space.from_srgb_linear(primary);
            assert!(
                c.iter().all(|&v| (-1e-6..=1.0).contains(&v)),
                "{space:?} {c:?}"
            );
            assert!(c.iter().any(|&v| v > 1e-3 && v < 0.999), "{space:?} {c:?}");
        }
    }
}

#[test]
fn wide_space_red_is_outside_srgb() {
    for space in WIDE_SPACES {
        let srgb = space.to_srgb_linear([1.0, 0.0, 0.0]);
        assert!(
            srgb.iter().any(|&v| !(0.0..=1.0).contains(&v)),
            "{space:?} {srgb:?}"
        );
    }
}

#[test]
fn gamma_spaces_encode_mid_grey_by_their_power_law() {
    let grey = crate::tone::srgb_oetf_scalar(0.18);
    for (space, gamma) in [
        (OutputColorSpace::AdobeRgb, ADOBE_RGB_GAMMA),
        (OutputColorSpace::ProPhoto, PROPHOTO_GAMMA),
    ] {
        let [encoded, ..] = space.encode_display([grey; 3]);
        assert!(
            (encoded - 0.18f32.powf(1.0 / gamma)).abs() < 1e-4,
            "{space:?} {encoded}"
        );
    }
}

#[test]
fn prophoto_roundtrip_is_identity() {
    let to_pp = srgb_lin_to_prophoto_matrix();
    let from_pp = prophoto_to_srgb_lin_matrix();
    for rgb in [[0.2, 0.5, 0.8], [0.9, 0.1, 0.3], [0.5, 0.5, 0.5]] {
        let round = mat3_vec(&from_pp, mat3_vec(&to_pp, rgb));
        for (a, b) in round.iter().zip(rgb.iter()) {
            assert!((a - b).abs() < 1e-3, "roundtrip {round:?} vs {rgb:?}");
        }
    }
}

#[test]
fn huesat_sampling_wraps_between_the_last_and_first_hue_bin() {
    let hue_div = 4usize;
    let sat_div = 2usize;
    let data: Vec<[f32; 3]> = Vec::from_fn(hue_div * sat_div, |i| {
        [(i % hue_div) as f32 * 10.0, 1.0, 1.0]
    });
    let map = HueSatMap {
        hue_div: hue_div as u32,
        sat_div: sat_div as u32,
        val_div: 1,
        encoding: HsvEncoding::Linear,
        data,
    };

    let wrapped = sample_huesat(&map, [5.4, 0.0, 0.5]);
    let want = 30.0 + (0.0 - 30.0) * 0.6;
    assert!(
        (wrapped[0] - want).abs() < 1e-4,
        "hue wrap gave {} not {want}",
        wrapped[0]
    );

    let zero = sample_huesat(&map, [0.0, 0.0, 0.5]);
    let full = sample_huesat(&map, [6.0, 0.0, 0.5]);
    assert!(
        (zero[0] - full[0]).abs() < 1e-4,
        "hue 0 and hue 6 must land on the same bin: {} vs {}",
        zero[0],
        full[0]
    );
}

#[test]
fn huesat_identity_map_preserves_color() {
    let map = HueSatMap {
        hue_div: 4,
        sat_div: 3,
        val_div: 1,
        encoding: HsvEncoding::Linear,
        data: vec![[0.0, 1.0, 1.0]; 12],
    };
    let to_pp = srgb_lin_to_prophoto_matrix();
    let from_pp = prophoto_to_srgb_lin_matrix();
    for rgb in [[0.3, 0.5, 0.7], [0.8, 0.2, 0.4]] {
        let out = apply_huesat(&map, &to_pp, &from_pp, rgb);
        for (a, b) in out.iter().zip(rgb.iter()) {
            assert!((a - b).abs() < 2e-3, "huesat identity {out:?} vs {rgb:?}");
        }
    }
}

#[test]
fn srgb_encoded_huesat_identity_preserves_color() {
    let map = HueSatMap {
        hue_div: 4,
        sat_div: 3,
        val_div: 3,
        encoding: HsvEncoding::Srgb,
        data: vec![[0.0, 1.0, 1.0]; 36],
    };
    let to_pp = srgb_lin_to_prophoto_matrix();
    let from_pp = prophoto_to_srgb_lin_matrix();
    let rgb = [0.3, 0.5, 0.7];
    let out = apply_huesat(&map, &to_pp, &from_pp, rgb);
    if out
        .iter()
        .zip(rgb.iter())
        .any(|(a, b)| (a - b).abs() >= 2e-3)
    {
        panic!("sRGB huesat identity {out:?} vs {rgb:?}");
    }
}

#[test]
fn dcp_finish_preserves_neutral_axis() {
    let map = HueSatMap {
        hue_div: 4,
        sat_div: 3,
        val_div: 3,
        encoding: HsvEncoding::Srgb,
        data: vec![[30.0, 1.5, 0.8]; 36],
    };
    let to_pp = srgb_lin_to_prophoto_matrix();
    let from_pp = prophoto_to_srgb_lin_matrix();
    let out = apply_dcp_finish(
        Some(&map),
        Some(&ToneCurve::new(DCP_FALLBACK_TONE_CURVE.to_vec())),
        &to_pp,
        &from_pp,
        [0.4, 0.4, 0.4],
    );
    if (out[0] - out[1]).abs() > 2e-3 || (out[1] - out[2]).abs() > 2e-3 {
        panic!("DCP finish shifted neutral axis: {out:?}");
    }
}

#[test]
fn dcp_finish_orders_looktable_before_tone_curve() {
    let look = HueSatMap {
        hue_div: 3,
        sat_div: 3,
        val_div: 1,
        encoding: HsvEncoding::Srgb,
        data: vec![[24.0, 1.3, 0.85]; 9],
    };
    let curve = ToneCurve::new(vec![[0.0f32, 0.0], [0.25, 0.4], [0.6, 0.55], [1.0, 1.0]]);
    let to_pp = srgb_lin_to_prophoto_matrix();
    let from_pp = prophoto_to_srgb_lin_matrix();
    let rgb = [0.62, 0.28, 0.16];

    let got = apply_dcp_finish(Some(&look), Some(&curve), &to_pp, &from_pp, rgb);

    let pp = mat3_vec(&to_pp, rgb);
    let correct = mat3_vec(
        &from_pp,
        apply_profile_tone_curve(&curve, apply_huesat_in_space(&look, pp, true)),
    );
    let wrong = mat3_vec(
        &from_pp,
        apply_huesat_in_space(&look, apply_profile_tone_curve(&curve, pp), true),
    );

    if (0..3).any(|i| (got[i] - correct[i]).abs() > 1e-6) {
        panic!("finish is not look-before-tone: {got:?} vs {correct:?}");
    }
    if (0..3).all(|i| (correct[i] - wrong[i]).abs() < 1e-4) {
        panic!("stage order is not observable; test cannot guard ordering");
    }
    let golden = [0.5450712, 0.38464665, 0.07066608];
    if (0..3).any(|i| (got[i] - golden[i]).abs() > 1e-4) {
        panic!("DCP finish golden drift: {got:?}");
    }
}

#[test]
fn dcp_base_table_golden() {
    let map = HueSatMap {
        hue_div: 2,
        sat_div: 2,
        val_div: 1,
        encoding: HsvEncoding::Linear,
        data: vec![[18.0, 0.75, 1.08]; 4],
    };
    let to_pp = srgb_lin_to_prophoto_matrix();
    let from_pp = prophoto_to_srgb_lin_matrix();
    let got = apply_huesat(&map, &to_pp, &from_pp, [0.5, 0.24, 0.11]);
    let golden = [0.4618022, 0.35953194, 0.17766672];
    if (0..3).any(|i| (got[i] - golden[i]).abs() > 1e-4) {
        panic!("DCP base table golden drift: {got:?}");
    }
}

#[test]
fn profile_tone_curve_preserves_hsv_hue() {
    let rgb = [0.72, 0.31, 0.18];
    let before = rgb_to_hsv(rgb);
    let out = apply_profile_tone_curve(&ToneCurve::new(DCP_FALLBACK_TONE_CURVE.to_vec()), rgb);
    let after = rgb_to_hsv(out);
    if (before[0] - after[0]).abs() > 1e-5 {
        panic!("profile tone shifted hue: {before:?} -> {after:?}");
    }
}

#[test]
fn tone_curve_is_monotonic_and_bounded() {
    let curve = ToneCurve::new(DCP_FALLBACK_TONE_CURVE.to_vec());
    let mut prev = -1.0;
    for i in 0..=20 {
        let x = i as f32 / 20.0;
        let y = curve.eval(x);
        assert!((0.0..=1.0).contains(&y));
        assert!(y >= prev - 1e-6, "not monotonic at {x}");
        prev = y;
    }
    assert!((curve.eval(0.0)).abs() < 1e-6);
    assert!((curve.eval(1.0) - 1.0).abs() < 1e-6);
}
