use std::f32::consts::PI;

use raw_pipeline::cpu::demosaic::malvar_he_cutler;
use raw_pipeline_testkit::demosaic::{BAYER_METHODS, BayerDemosaic, Score, mosaic, score};

const EDGE: usize = 192;
const SUPERSAMPLE: usize = 4;
const RED: [f32; 3] = [0.6, 0.08, 0.04];
const BLUE: [f32; 3] = [0.04, 0.16, 0.5];
const CFA_PHASES: [&str; 4] = ["RGGB", "BGGR", "GRBG", "GBRG"];

struct Reference {
    name: &'static str,
    rgb: Vec<f32>,
    mhc_floor: Score,
}

fn render(shade: impl Fn(f32, f32) -> [f32; 3]) -> Vec<f32> {
    let samples = (SUPERSAMPLE * SUPERSAMPLE) as f32;
    (0..EDGE * EDGE)
        .flat_map(|i| {
            let (x, y) = ((i % EDGE) as f32, (i / EDGE) as f32);
            (0..SUPERSAMPLE * SUPERSAMPLE)
                .map(|s| {
                    let dx = ((s % SUPERSAMPLE) as f32 + 0.5) / SUPERSAMPLE as f32;
                    let dy = ((s / SUPERSAMPLE) as f32 + 0.5) / SUPERSAMPLE as f32;
                    shade(x + dx, y + dy)
                })
                .fold([0.0f32; 3], |acc, c| {
                    [acc[0] + c[0], acc[1] + c[1], acc[2] + c[2]]
                })
                .map(|v| v / samples)
        })
        .collect()
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t)
}

fn zone_plate() -> Vec<f32> {
    let half = EDGE as f32 / 2.0;
    let reach = 2.0 * half * 2f32.sqrt();
    render(|x, y| {
        let r2 = (x - half).powi(2) + (y - half).powi(2);
        let v = 0.05 + 0.35 * (0.5 + 0.5 * (PI * r2 / reach).cos());
        [v; 3]
    })
}

fn colour_disc() -> Vec<f32> {
    let half = EDGE as f32 / 2.0;
    let radius = EDGE as f32 * 0.35;
    render(|x, y| {
        let inside = (x - half).powi(2) + (y - half).powi(2) < radius * radius;
        if inside { RED } else { BLUE }
    })
}

fn chroma_grating() -> Vec<f32> {
    let (sin, cos) = (PI / 6.0).sin_cos();
    render(|x, y| {
        let t = 0.5 + 0.5 * (2.0 * PI * 0.18 * (x * cos + y * sin)).cos();
        mix(RED, BLUE, t)
    })
}

fn references() -> [Reference; 3] {
    [
        Reference {
            name: "zone plate",
            rgb: zone_plate(),
            mhc_floor: Score {
                cpsnr: 30.2,
                delta_e: 4.5,
                zipper: 0.535,
            },
        },
        Reference {
            name: "colour disc",
            rgb: colour_disc(),
            mhc_floor: Score {
                cpsnr: 30.3,
                delta_e: 0.63,
                zipper: 0.065,
            },
        },
        Reference {
            name: "chroma grating",
            rgb: chroma_grating(),
            mhc_floor: Score {
                cpsnr: 18.4,
                delta_e: 10.9,
                zipper: 0.675,
            },
        },
    ]
}

fn mean_score(rgb: &[f32], method: BayerDemosaic) -> Score {
    let scores = CFA_PHASES.map(|cfa| {
        score(
            rgb,
            &method(&mosaic(rgb, EDGE, cfa), EDGE, EDGE, cfa),
            EDGE,
            EDGE,
        )
    });
    let n = scores.len() as f64;
    Score {
        cpsnr: scores.iter().map(|s| s.cpsnr).sum::<f64>() / n,
        delta_e: scores.iter().map(|s| s.delta_e).sum::<f64>() / n,
        zipper: scores.iter().map(|s| s.zipper).sum::<f64>() / n,
    }
}

#[test]
fn a_perfect_reconstruction_scores_perfectly() {
    let rgb = colour_disc();
    let got = score(&rgb, &rgb, EDGE, EDGE);
    if got.cpsnr != f64::INFINITY || got.delta_e != 0.0 || got.zipper != 0.0 {
        panic!("identity scored {got:?}");
    }
}

#[test]
fn mosaic_keeps_one_channel_per_photosite() {
    let rgb = Vec::from_fn(4 * 3, |i| (i % 3) as f32 + 1.0);
    for (cfa, want) in [
        ("RGGB", [1.0, 2.0, 2.0, 3.0]),
        ("GBRG", [2.0, 3.0, 1.0, 2.0]),
    ] {
        let got = mosaic(&rgb, 2, cfa);
        if got != want {
            panic!("{cfa}: {got:?}");
        }
    }
}

#[test]
fn mhc_holds_its_quality_on_synthetic_references() {
    for reference in references() {
        for (name, method) in BAYER_METHODS {
            let got = mean_score(&reference.rgb, method);
            println!(
                "{} {name}: cpsnr {:.2} dB, delta e {:.3}, zipper {:.4}",
                reference.name, got.cpsnr, got.delta_e, got.zipper
            );
        }
        let mhc = mean_score(&reference.rgb, malvar_he_cutler);
        let floor = reference.mhc_floor;
        if mhc.cpsnr < floor.cpsnr || mhc.delta_e > floor.delta_e || mhc.zipper > floor.zipper {
            panic!("{}: mhc scored {mhc:?}, floor {floor:?}", reference.name);
        }
    }
}
