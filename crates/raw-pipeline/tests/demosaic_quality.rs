use std::f32::consts::PI;

use raw_pipeline_testkit::demosaic::{
    BAYER_METHODS, Method, Score, XTRANS, XTRANS_METHODS, mosaic, score, shifted,
};

const EDGE: usize = 192;
const SUPERSAMPLE: usize = 4;
const RED: [f32; 3] = [0.6, 0.08, 0.04];
const BLUE: [f32; 3] = [0.04, 0.16, 0.5];
const BAYER_PHASES: [&str; 4] = ["RGGB", "BGGR", "GRBG", "GBRG"];
const XTRANS_SHIFTS: [(usize, usize); 4] = [(0, 0), (1, 0), (3, 2), (5, 5)];
const CAMERA_GAINS: [f32; 3] = [2.0, 1.0, 1.5];

struct Reference {
    name: &'static str,
    rgb: Vec<f32>,
    bayer_floor: Score,
    xtrans_floor: Score,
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
            bayer_floor: Score {
                cpsnr: 32.1,
                delta_e: 3.12,
                zipper: 0.152,
            },
            xtrans_floor: Score {
                cpsnr: 20.1,
                delta_e: 12.3,
                zipper: 0.725,
            },
        },
        Reference {
            name: "colour disc",
            rgb: colour_disc(),
            bayer_floor: Score {
                cpsnr: 36.9,
                delta_e: 0.24,
                zipper: 0.044,
            },
            xtrans_floor: Score {
                cpsnr: 32.3,
                delta_e: 0.53,
                zipper: 0.066,
            },
        },
        Reference {
            name: "chroma grating",
            rgb: chroma_grating(),
            bayer_floor: Score {
                cpsnr: 30.6,
                delta_e: 2.3,
                zipper: 0.235,
            },
            xtrans_floor: Score {
                cpsnr: 21.4,
                delta_e: 8.5,
                zipper: 0.525,
            },
        },
    ]
}

fn mean_score(rgb: &[f32], method: Method, phases: &[String]) -> Score {
    let scores: Vec<Score> = phases
        .iter()
        .map(|cfa| {
            let camera = Vec::from_fn(rgb.len(), |i| rgb[i] / CAMERA_GAINS[i % 3]);
            let out = method(&mosaic(&camera, EDGE, cfa), (EDGE, EDGE), cfa, CAMERA_GAINS);
            let out = Vec::from_fn(out.len(), |i| out[i] * CAMERA_GAINS[i % 3]);
            score(rgb, &out, EDGE, EDGE)
        })
        .collect();
    let n = scores.len() as f64;
    Score {
        cpsnr: scores.iter().map(|s| s.cpsnr).sum::<f64>() / n,
        delta_e: scores.iter().map(|s| s.delta_e).sum::<f64>() / n,
        zipper: scores.iter().map(|s| s.zipper).sum::<f64>() / n,
    }
}

fn holds_floors(
    methods: &[(&str, Method)],
    shipped: &str,
    phases: &[String],
    floor: fn(&Reference) -> Score,
) {
    let Some(&(_, shipped_method)) = methods.iter().find(|(name, _)| *name == shipped) else {
        panic!("no demosaic method {shipped}");
    };
    for reference in references() {
        for &(name, method) in methods {
            let got = mean_score(&reference.rgb, method, phases);
            println!(
                "{} {name}: cpsnr {:.2} dB, delta e {:.3}, zipper {:.4}",
                reference.name, got.cpsnr, got.delta_e, got.zipper
            );
        }
        let got = mean_score(&reference.rgb, shipped_method, phases);
        let floor = floor(&reference);
        if got.cpsnr < floor.cpsnr || got.delta_e > floor.delta_e || got.zipper > floor.zipper {
            panic!(
                "{}: {shipped} scored {got:?}, floor {floor:?}",
                reference.name
            );
        }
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
        (XTRANS, [2.0, 2.0, 2.0, 2.0]),
        (&shifted(XTRANS, 2, 2), [2.0, 1.0, 3.0, 2.0]),
    ] {
        let got = mosaic(&rgb, 2, cfa);
        if got != want {
            panic!("{cfa}: {got:?}");
        }
    }
}

#[test]
fn rcd_holds_its_quality_on_synthetic_references() {
    let phases = BAYER_PHASES.map(String::from);
    holds_floors(&BAYER_METHODS, "rcd", &phases, |r| r.bayer_floor);
}

#[test]
fn xtrans_holds_its_quality_on_synthetic_references() {
    let phases = XTRANS_SHIFTS.map(|(sx, sy)| shifted(XTRANS, sx, sy));
    holds_floors(
        &XTRANS_METHODS,
        "colour difference unbalanced",
        &phases,
        |r| r.xtrans_floor,
    );
}
