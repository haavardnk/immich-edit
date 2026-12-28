use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use raw_pipeline::cpu::demosaic::rcd;
use raw_pipeline::cpu::{render, run_pipeline_ops};
use raw_pipeline::edits::{
    BasicEdits, CurvePoint, CurvePoints, CurvesEdits, DetailEdits, Edits, ToneEdits, WhiteBalance,
};
use raw_pipeline::ops::capture_sharpen::CaptureSigma;
use raw_pipeline::ops::{LinearImage, OpContext, OpScratch, RenderContext};
use raw_pipeline_testkit::frames::{as_raw, synthetic_bayer_frame};
use raw_pipeline_testkit::render::rgb8_opts;

const W: usize = 1024;
const H: usize = 1024;

fn make_image(w: usize, h: usize) -> LinearImage {
    let mut rgb = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / w as f32;
            let v = y as f32 / h as f32;
            rgb.push(0.2 + 0.6 * u);
            rgb.push(0.15 + 0.7 * v);
            rgb.push(0.25 + 0.5 * (u * v));
        }
    }
    LinearImage::new(rgb, w, h)
}

fn ctx() -> OpContext {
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
            capture_sigma: Some(CaptureSigma::uniform(0.7)),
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
            ..DetailEdits::default()
        },
        ..Default::default()
    }
}

fn bench_ops(c: &mut Criterion) {
    let base = make_image(W, H);
    let ctx = ctx();
    let mut group = c.benchmark_group("cpu_ops");
    group.throughput(Throughput::Elements((W * H) as u64));
    for (label, edits) in [
        ("identity", edits_identity()),
        ("typical", edits_typical()),
        ("full", edits_full()),
        ("detail_heavy", edits_detail_heavy()),
    ] {
        group.bench_with_input(BenchmarkId::from_parameter(label), &edits, |b, edits| {
            b.iter_batched(
                || LinearImage::new(base.rgb.clone(), base.width, base.height),
                |mut img| {
                    run_pipeline_ops(&mut img, &ctx, edits, &raw_pipeline::empty_rasters(), None)
                        .unwrap()
                },
                criterion::BatchSize::LargeInput,
            );
        });
    }
    group.finish();
}

fn bench_demosaic(c: &mut Criterion) {
    let frame = synthetic_bayer_frame(W, H, "RGGB");
    let mut group = c.benchmark_group("cpu_demosaic");
    group.throughput(Throughput::Elements((W * H) as u64));
    group.bench_function("rcd", |b| {
        b.iter(|| rcd(&frame.data, W, H, &frame.cfa_pattern, [1.0; 3]));
    });
    group.bench_function("rcd_balanced", |b| {
        b.iter(|| rcd(&frame.data, W, H, &frame.cfa_pattern, [2.0, 1.0, 1.5]));
    });
    group.finish();
}

fn bench_render(c: &mut Criterion) {
    let frame = as_raw(synthetic_bayer_frame(W, H, "RGGB"));
    let options = rgb8_opts(W as u32);
    let mut group = c.benchmark_group("cpu_render");
    group.throughput(Throughput::Elements((W * H) as u64));
    for (label, edits) in [("typical", edits_typical()), ("full", edits_full())] {
        group.bench_with_input(BenchmarkId::from_parameter(label), &edits, |b, edits| {
            b.iter(|| render(&frame, edits, &options).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, bench_ops, bench_demosaic, bench_render);
criterion_main!(benches);
