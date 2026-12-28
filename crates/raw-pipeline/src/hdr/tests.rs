use super::*;
use crate::color::{DCP_FALLBACK_TONE_CURVE, DEFAULT_COLOR_TONE_CURVE};

fn profiles() -> Vec<(&'static str, Option<ToneCurve>)> {
    vec![
        ("flat", None),
        (
            "default color",
            Some(ToneCurve::new(DEFAULT_COLOR_TONE_CURVE.to_vec())),
        ),
        (
            "adobe fallback",
            Some(ToneCurve::new(DCP_FALLBACK_TONE_CURVE.to_vec())),
        ),
    ]
}

const CLIPS: [f32; 3] = [CLIP_REFERENCE_STOPS, 2.5, 6.0];

fn each_curve(test: impl Fn(&str, f32, f32, &GainCurve, Option<&ToneCurve>)) {
    for (name, tone) in profiles() {
        for headroom in [1.0, 2.0, 3.0, 4.0] {
            for clip in CLIPS {
                let curve = GainCurve::new(headroom, clip, tone.as_ref());
                test(name, headroom, clip, &curve, tone.as_ref());
            }
        }
    }
}

fn scene_samples() -> impl Iterator<Item = f32> {
    (0..=4000).map(|i| 2f32.powf(-6.0 + i as f32 * 0.004))
}

#[test]
fn nothing_at_or_below_the_knee_gains() {
    each_curve(|name, headroom, _, curve, tone| {
        for m in scene_samples().take_while(|m| *m <= curve.knee) {
            let gain = curve.log2_gain(m, sdr_tone(tone, m));
            if gain != 0.0 {
                panic!(
                    "{name} +{headroom}: m {m} under knee {} gained {gain}",
                    curve.knee
                );
            }
        }
    });
}

#[test]
fn hdr_tone_rises_smoothly_and_stays_under_the_limit() {
    each_curve(|name, headroom, _, curve, _| {
        let mut last = curve.knee_y;
        for m in scene_samples().filter(|m| *m > curve.knee) {
            let y = curve.hdr_log2(m);
            if y < last || y > headroom {
                panic!("{name} +{headroom}: m {m} gave {y} after {last}");
            }
            last = y;
        }
    });
}

#[test]
fn hdr_tone_joins_the_profile_with_its_slope() {
    each_curve(|name, headroom, _, curve, tone| {
        if (curve.hdr_log2(curve.knee) - curve.knee_y).abs() > 1e-5 {
            panic!("{name} +{headroom}: the shoulder starts off the profile");
        }
        let step = 1e-3f32;
        let right = (curve.hdr_log2(curve.knee * 2f32.powf(step)) - curve.knee_y) / step;
        let left = match tone {
            Some(t) => log_slope(t, curve.knee, 1.0 / SLOPE_STEPS as f32),
            None => 1.0,
        };
        if (right - left).abs() > 0.01 {
            panic!("{name} +{headroom}: slope {right} right of the knee, {left} on the profile");
        }
    });
}

#[test]
fn the_reference_clip_lands_at_least_half_a_stop_under_the_limit() {
    each_curve(|name, headroom, clip, curve, _| {
        let y = curve.hdr_log2(2f32.powf(clip));
        let expected = headroom - CLIP_MARGIN_STOPS;
        let missed = match curve.beta > 0.0 {
            true => (y - expected).abs() > 1e-3,
            false => y < expected,
        };
        if missed || y > headroom {
            panic!("{name} +{headroom}: clip {clip} at {y}, expected {expected}");
        }
    });
}

#[test]
fn hdr_is_never_darker_than_sdr() {
    each_curve(|name, headroom, _, curve, tone| {
        for m in scene_samples() {
            let gain = curve.log2_gain(m, sdr_tone(tone, m));
            if gain < 0.0 || !gain.is_finite() {
                panic!("{name} +{headroom}: m {m} gain {gain}");
            }
        }
    });
}

#[test]
fn a_flat_render_gains_only_above_sdr_white() {
    let curve = GainCurve::new(2.0, CLIP_REFERENCE_STOPS, None);
    if curve.knee != 1.0 {
        panic!("flat knee at {}", curve.knee);
    }
    if curve.log2_gain(1.5, 1.0) <= 0.0 {
        panic!("light above white gained nothing");
    }
}

#[test]
fn profile_curves_start_where_they_compress_highlights() {
    let tone = ToneCurve::new(DEFAULT_COLOR_TONE_CURVE.to_vec());
    let curve = GainCurve::new(2.0, CLIP_REFERENCE_STOPS, Some(&tone));
    if !(0.5..0.7).contains(&curve.knee) {
        panic!("default colour knee at {}", curve.knee);
    }
}

fn meta(baseline_ev: f32) -> FrameMeta {
    FrameMeta {
        width: 1,
        height: 1,
        wb_coeffs: [1.0; 4],
        xyz_to_cam: [[0.0; 3]; 4],
        color_matrices: Vec::new(),
        orientation: (false, false, false),
        is_raw: true,
        capture_sigma: None,
        baseline_ev,
        model: String::new(),
        source_hdr: None,
    }
}

#[test]
fn only_a_requested_render_of_an_hdr_photo_gains() {
    let mut edits = Edits::default();
    edits.hdr.enabled = Some(true);
    let asked = RenderOptions {
        hdr: true,
        ..Default::default()
    };
    if HdrGain::for_render(&edits, &asked, None, &meta(0.0)).is_none() {
        panic!("an hdr photo rendered with hdr asked had no gain");
    }
    if HdrGain::for_render(&edits, &RenderOptions::default(), None, &meta(0.0)).is_some() {
        panic!("a render that did not ask for hdr got a gain");
    }
    if HdrGain::for_render(&Edits::default(), &asked, None, &meta(0.0)).is_some() {
        panic!("a photo with hdr off got a gain");
    }
    let masked = RenderOptions {
        preview_mode: PreviewMode::SharpenMask,
        ..asked
    };
    if HdrGain::for_render(&edits, &masked, None, &meta(0.0)).is_some() {
        panic!("a preview mode got a gain");
    }
}

#[test]
fn raised_exposure_moves_the_clip_reference_with_it() {
    let opts = RenderOptions {
        hdr: true,
        ..Default::default()
    };
    let curve = |ev: f64| {
        let mut edits = Edits::default();
        edits.hdr.enabled = Some(true);
        edits.basic.exposure_ev = ev;
        HdrGain::for_render(&edits, &opts, None, &meta(0.0))
            .unwrap()
            .curve
    };
    let (base, raised, lowered) = (curve(0.0), curve(1.5), curve(-1.0));
    let limit = headroom_stops(&Edits::default(), None) - CLIP_MARGIN_STOPS;
    let at = |c: &GainCurve, stops: f32| c.hdr_log2(2f32.powf(stops));
    let landed = [at(&base, 1.0), at(&raised, 2.5), at(&lowered, 1.0)];
    if landed.iter().any(|y| (y - limit).abs() > 1e-3) {
        panic!("clip references landed at {landed:?}, expected {limit}");
    }
    if at(&raised, 1.0) >= at(&base, 1.0) - 0.25 {
        panic!("+1.5 EV still crowds one stop over white under the limit");
    }
}

#[test]
fn a_brighter_file_baseline_moves_the_clip_reference_with_it() {
    let clip = |baseline: f32, ev: f64| {
        let mut edits = Edits::default();
        edits.basic.exposure_ev = ev;
        clip_stops(&edits, &meta(baseline)) - CLIP_REFERENCE_STOPS
    };
    let landed = [
        clip(1.0, 0.0),
        clip(1.0, 0.5),
        clip(1.0, -0.5),
        clip(-0.75, 0.0),
    ];
    assert_eq!(landed, [1.0, 1.5, 0.5, 0.0]);
}

#[test]
fn a_look_table_keeps_the_peak_of_pixels_over_white() {
    let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let neutral = HueSatMap {
        hue_div: 6,
        sat_div: 4,
        val_div: 1,
        encoding: crate::dcp::HsvEncoding::Linear,
        data: vec![[0.0, 1.0, 1.0]; 24],
    };
    let ramp: Vec<f32> = (0..=200)
        .flat_map(|i| {
            let k = 0.5 + i as f32 * 0.03;
            [0.6 * k, 0.8 * k, k]
        })
        .collect();
    let plane = |look: Option<&HueSatMap>| {
        HdrGain {
            curve: GainCurve::new(2.0, 4.0, None),
            look,
            tone: None,
            to_pp: identity,
        }
        .log2_plane(&ramp)
    };
    let looked = plane(Some(&neutral));
    let plain = plane(None);
    for (i, (a, b)) in looked.iter().zip(&plain).enumerate() {
        if (a.to_f32() - b.to_f32()).abs() > 0.01 {
            panic!("pixel {i}: a neutral look gave gain {a} where none gave {b}");
        }
    }
}
