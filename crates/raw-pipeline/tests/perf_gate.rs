use raw_pipeline::cpu::run_pipeline_ops;
use raw_pipeline::edits::{
    BasicEdits, CurvePoint, CurvePoints, CurvesEdits, DetailEdits, Edits, ToneEdits, WhiteBalance,
};
use raw_pipeline::ops::capture_sharpen::CaptureSigma;
use raw_pipeline::ops::{LinearImage, OpContext, OpScratch, RenderContext};
use raw_pipeline_testkit::fixtures::{baseline_path, fixture_path};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

const W: usize = 512;
const H: usize = 512;
const ITERS: usize = 7;
const REGRESSION_FACTOR: f64 = 2.0;

#[derive(Serialize, Deserialize, PartialEq)]
struct PerfBaseline {
    median_ns: BTreeMap<String, u64>,
}

fn make_image(w: usize, h: usize) -> LinearImage {
    let mut rgb = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / w as f32;
            let v = y as f32 / h as f32;
            let texture = 0.05
                * ((x as f32 * 0.9).sin() * (y as f32 * 0.7).cos()
                    + (x as f32 * 0.31 + y as f32 * 0.23).sin());
            rgb.push(0.2 + 0.6 * u + texture);
            rgb.push(0.15 + 0.7 * v + texture);
            rgb.push(0.25 + 0.5 * (u * v) + texture);
        }
    }
    LinearImage::new(rgb, w, h)
}

fn ctx_with_sigma(capture_sigma: Option<f32>) -> OpContext {
    OpContext {
        render: RenderContext {
            wb_coeffs: [2.1, 1.0, 1.45, 1.0],
            cam_to_srgb: [
                [1.85, -0.65, -0.20],
                [-0.20, 1.45, -0.25],
                [0.02, -0.45, 1.43],
            ],
            file_gain: 1.0,
            is_raw: true,
            capture_sigma: capture_sigma.map(CaptureSigma::uniform),
            preview_mode: raw_pipeline::frame::PreviewMode::None,
            roi: None,
            white: raw_pipeline::color::SceneWhite::Display,
            dcp: None,
            output_scale: 1.0,
        },
        scratch: OpScratch::default(),
    }
}

fn edits_identity() -> Edits {
    Edits::default()
}

fn edits_typical() -> Edits {
    Edits {
        basic: BasicEdits {
            exposure_ev: 0.4,
            contrast: 25.0,
            saturation: 10.0,
            curves: CurvesEdits {
                composite: CurvePoints {
                    points: vec![
                        CurvePoint { x: 0.0, y: 0.05 },
                        CurvePoint { x: 0.5, y: 0.55 },
                        CurvePoint { x: 1.0, y: 0.98 },
                    ],
                },
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    }
}

fn edits_full() -> Edits {
    Edits {
        basic: BasicEdits {
            exposure_ev: 0.6,
            brightness: 20.0,
            contrast: 30.0,
            saturation: 15.0,
            vibrance: 25.0,
            white_balance: WhiteBalance::Relative {
                temp: 12.0,
                tint: -5.0,
            },
            texture: 20.0,
            clarity: 15.0,
            dehaze: 10.0,
            curves: CurvesEdits {
                composite: CurvePoints {
                    points: vec![
                        CurvePoint { x: 0.0, y: 0.02 },
                        CurvePoint { x: 0.3, y: 0.28 },
                        CurvePoint { x: 0.7, y: 0.75 },
                        CurvePoint { x: 1.0, y: 0.96 },
                    ],
                },
                ..Default::default()
            },
        },
        tone: ToneEdits {
            highlights: -30.0,
            shadows: 25.0,
            blacks: 10.0,
            whites: -15.0,
        },
        ..Default::default()
    }
}

fn edits_detail_heavy() -> Edits {
    Edits {
        detail: DetailEdits {
            sharpen_amount: Some(80.0),
            sharpen_radius: 1.2,
            sharpen_detail: 40.0,
            sharpen_masking: 30.0,
            luma_nr_amount: 60.0,
            luma_nr_detail: 50.0,
            luma_nr_contrast: 20.0,
            color_nr_amount: 50.0,
            color_nr_detail: 50.0,
            color_nr_smoothness: 25.0,
            capture_sharpen: true,
            capture_corner_boost: 0.0,
            ai_denoise: false,
            ai_denoise_strength: raw_pipeline::edits::AI_DENOISE_STRENGTH,
            ai_denoise_detail: 0.0,
        },
        ..Default::default()
    }
}

fn measure(label: &str, edits: &Edits, base: &LinearImage, capture_sigma: Option<f32>) -> u64 {
    let ctx = ctx_with_sigma(capture_sigma);
    let rasters = raw_pipeline::empty_rasters();
    for _ in 0..2 {
        let mut img = LinearImage::new(base.rgb.clone(), base.width, base.height);
        run_pipeline_ops(&mut img, &ctx, edits, &rasters, None).unwrap();
    }
    let mut samples: Vec<u64> = Vec::with_capacity(ITERS);
    for _ in 0..ITERS {
        let mut img = LinearImage::new(base.rgb.clone(), base.width, base.height);
        let t = Instant::now();
        run_pipeline_ops(&mut img, &ctx, edits, &rasters, None).unwrap();
        samples.push(t.elapsed().as_nanos() as u64);
    }
    samples.sort();
    let median = samples[samples.len() / 2];
    eprintln!(
        "perf {label}: median {median} ns ({} samples)",
        samples.len()
    );
    median
}

#[test]
fn perf_gate_pipeline_profiles() {
    if std::env::var_os("PERF_GATE").is_none() && std::env::var_os("BAKE_PERF_GATE").is_none() {
        eprintln!("skip: set PERF_GATE=1 to enforce, BAKE_PERF_GATE=1 to regenerate baseline");
        return;
    }
    let base = make_image(W, H);
    let profiles: [(&str, Edits, Option<f32>); 5] = [
        ("identity", edits_identity(), None),
        ("typical", edits_typical(), None),
        ("full", edits_full(), None),
        ("detail_heavy", edits_detail_heavy(), None),
        ("capture_sharpen", edits_identity(), Some(0.7)),
    ];
    let measured: BTreeMap<String, u64> = profiles
        .iter()
        .map(|(name, e, sigma)| ((*name).to_string(), measure(name, e, &base, *sigma)))
        .collect();

    let baseline_file = baseline_path("perf_gate.json");
    if std::env::var_os("BAKE_PERF_GATE").is_some() {
        let bl = PerfBaseline {
            median_ns: measured,
        };
        let json = serde_json::to_string_pretty(&bl).unwrap();
        std::fs::write(&baseline_file, json).unwrap();
        eprintln!("baked perf baseline to {}", baseline_file.display());
        return;
    }

    let raw = std::fs::read_to_string(&baseline_file)
        .expect("perf_gate.json missing — run BAKE_PERF_GATE=1");
    let baseline: PerfBaseline = serde_json::from_str(&raw).unwrap();
    let mut failures: Vec<String> = Vec::new();
    for (name, observed) in &measured {
        let baseline_ns = baseline
            .median_ns
            .get(name)
            .copied()
            .unwrap_or_else(|| panic!("baseline missing entry for {name}"));
        let ratio = *observed as f64 / baseline_ns as f64;
        eprintln!(
            "perf {name}: ratio {:.2}x (baseline {} ns)",
            ratio, baseline_ns
        );
        if ratio > REGRESSION_FACTOR {
            failures.push(format!(
                "{name}: {observed} ns > {:.1}x baseline {baseline_ns} ns",
                REGRESSION_FACTOR
            ));
        }
    }
    if !failures.is_empty() {
        panic!("perf regressions:\n  {}", failures.join("\n  "));
    }
}

const RENDER_FIXTURE: &str = "Sony_ILCE-7S_14bit_14bit_compressed_3-2.arw";
const RENDER_ITERS: usize = 3;

fn render_options(max_edge: u32, quality: bool) -> raw_pipeline::frame::RenderOptions {
    raw_pipeline::frame::RenderOptions {
        max_edge,
        quality,
        histogram: true,
        ..Default::default()
    }
}

fn measure_render(
    label: &str,
    frame: &raw_pipeline::frame::RawFrame,
    edits: &Edits,
    options: &raw_pipeline::frame::RenderOptions,
) -> u64 {
    raw_pipeline::cpu::render(frame, edits, options).unwrap();
    let mut samples: Vec<u64> = Vec::with_capacity(RENDER_ITERS);
    for _ in 0..RENDER_ITERS {
        let t = Instant::now();
        raw_pipeline::cpu::render(frame, edits, options).unwrap();
        samples.push(t.elapsed().as_nanos() as u64);
    }
    samples.sort();
    let median = samples[samples.len() / 2];
    eprintln!("perf {label}: median {} ms", median / 1_000_000);
    median
}

#[test]
fn perf_gate_full_render() {
    if std::env::var_os("PERF_GATE").is_none() && std::env::var_os("BAKE_PERF_GATE").is_none() {
        eprintln!("skip: set PERF_GATE=1 to enforce, BAKE_PERF_GATE=1 to regenerate baseline");
        return;
    }
    let path = fixture_path(RENDER_FIXTURE);
    if !path.exists() {
        eprintln!("skip: {RENDER_FIXTURE} missing");
        return;
    }
    let bytes = std::fs::read(&path).unwrap();
    let frame = raw_pipeline::decode::decode(&bytes).unwrap();
    let profiles: [(&str, u32, bool); 3] = [
        ("preview_identity", 1600, false),
        ("preview_full_edits", 900, false),
        ("export_quality", 65535, true),
    ];
    let measured: BTreeMap<String, u64> = profiles
        .iter()
        .map(|(name, max_edge, quality)| {
            let edits = if *name == "preview_full_edits" {
                edits_full()
            } else {
                edits_identity()
            };
            let opts = render_options(*max_edge, *quality);
            (
                (*name).to_string(),
                measure_render(name, &frame, &edits, &opts),
            )
        })
        .collect();

    let baseline_file = baseline_path("perf_gate_render.json");
    if std::env::var_os("BAKE_PERF_GATE").is_some() {
        let bl = PerfBaseline {
            median_ns: measured,
        };
        std::fs::write(&baseline_file, serde_json::to_string_pretty(&bl).unwrap()).unwrap();
        eprintln!("baked render perf baseline");
        return;
    }

    let raw = std::fs::read_to_string(&baseline_file)
        .expect("perf_gate_render.json missing — run BAKE_PERF_GATE=1");
    let baseline: PerfBaseline = serde_json::from_str(&raw).unwrap();
    let mut failures: Vec<String> = Vec::new();
    for (name, observed) in &measured {
        let baseline_ns = baseline
            .median_ns
            .get(name)
            .copied()
            .unwrap_or_else(|| panic!("baseline missing entry for {name}"));
        let ratio = *observed as f64 / baseline_ns as f64;
        eprintln!(
            "perf {name}: ratio {ratio:.2}x (baseline {} ms)",
            baseline_ns / 1_000_000
        );
        if ratio > REGRESSION_FACTOR {
            failures.push(format!(
                "{name}: {observed} ns > {REGRESSION_FACTOR:.1}x baseline {baseline_ns} ns"
            ));
        }
    }
    if !failures.is_empty() {
        panic!("render perf regressions:\n  {}", failures.join("\n  "));
    }
}
