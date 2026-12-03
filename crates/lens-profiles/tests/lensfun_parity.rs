use std::fs;
use std::path::Path;

use lens_profiles::{
    Calibration, Catalog, Distortion, FocalRange, Lens, Localized, Setting, Tca, Vignetting,
};
use serde::Deserialize;

const FIXTURE: &str = "tests/fixtures/lensfun.json";
const SYNTHETIC_FOCAL: f32 = 24.0;
const SYNTHETIC_ASPECT: f32 = 1.5;
const VIGNETTING_SAMPLES: u32 = 50;

#[derive(Deserialize)]
struct Fixture {
    width: f64,
    height: f64,
    probes: Vec<[f64; 2]>,
    synthetic: Synthetic,
    lenses: Vec<FixtureLens>,
}

#[derive(Deserialize)]
struct Synthetic {
    distortion: Vec<SyntheticDistortion>,
    tca: Vec<SyntheticTca>,
}

#[derive(Deserialize)]
struct SyntheticDistortion {
    model: DistortionModel,
    crop: f32,
    out: Vec<[f64; 2]>,
}

#[derive(Deserialize)]
struct SyntheticTca {
    model: TcaModel,
    out: Vec<[f64; 4]>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum DistortionModel {
    Poly3([f32; 1]),
    Poly5([f32; 2]),
    Ptlens([f32; 3]),
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum TcaModel {
    Linear([f32; 2]),
    Poly3 { red: [f32; 3], blue: [f32; 3] },
}

#[derive(Deserialize)]
struct FixtureLens {
    model: String,
    crop: f32,
    aspect: f32,
    focal_range: [f32; 2],
    distortion: Vec<FixtureCalibration<DistortionModel>>,
    tca: Vec<FixtureCalibration<TcaModel>>,
    vignetting: Vec<[f32; 6]>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct FixtureCalibration<M> {
    focal: f32,
    model: M,
}

#[derive(Deserialize)]
struct Case {
    focal: f32,
    distortion: Option<Vec<[f64; 2]>>,
    tca: Option<Vec<[f64; 4]>>,
    vignetting: Vec<VignettingCase>,
}

#[derive(Deserialize)]
struct VignettingCase {
    aperture: f32,
    distance: f32,
    k: Option<[f32; 3]>,
}

impl From<DistortionModel> for Distortion {
    fn from(model: DistortionModel) -> Self {
        match model {
            DistortionModel::Poly3([k1]) => Self::Poly3 { k1 },
            DistortionModel::Poly5([k1, k2]) => Self::Poly5 { k1, k2 },
            DistortionModel::Ptlens([a, b, c]) => Self::Ptlens { a, b, c },
        }
    }
}

impl From<TcaModel> for Tca {
    fn from(model: TcaModel) -> Self {
        match model {
            TcaModel::Linear([kr, kb]) => Self::Linear { kr, kb },
            TcaModel::Poly3 { red, blue } => Self::Poly3 { red, blue },
        }
    }
}

fn fixture() -> Fixture {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    serde_json::from_str(&fs::read_to_string(path).expect("lensfun fixture"))
        .expect("valid lensfun fixture")
}

fn lens(model: &str, crop: f32, aspect: f32, focal: [f32; 2]) -> Lens {
    Lens {
        maker: Localized::new("Fixture"),
        model: Localized::new(model),
        mounts: Vec::new(),
        focal: Some(FocalRange {
            min: focal[0],
            max: focal[1],
        }),
        aperture: None,
        crop,
        aspect,
        distortion: Vec::new(),
        tca: Vec::new(),
        vignetting: Vec::new(),
    }
}

impl FixtureLens {
    fn lens(&self) -> Lens {
        Lens {
            distortion: self
                .distortion
                .iter()
                .map(|c| Calibration {
                    focal: c.focal,
                    model: c.model.into(),
                })
                .collect(),
            tca: self
                .tca
                .iter()
                .map(|c| Calibration {
                    focal: c.focal,
                    model: c.model.into(),
                })
                .collect(),
            vignetting: self
                .vignetting
                .iter()
                .map(|&[focal, aperture, distance, k1, k2, k3]| Vignetting {
                    focal,
                    aperture,
                    distance,
                    k: [k1, k2, k3],
                })
                .collect(),
            ..lens(&self.model, self.crop, self.aspect, self.focal_range)
        }
    }
}

struct Frame {
    center: [f64; 2],
    half_diagonal: f64,
    probes: Vec<[f64; 2]>,
}

impl Frame {
    fn new(fixture: &Fixture) -> Self {
        Self {
            center: [(fixture.width - 1.0) / 2.0, (fixture.height - 1.0) / 2.0],
            half_diagonal: fixture.width.hypot(fixture.height) / 2.0,
            probes: fixture.probes.clone(),
        }
    }

    fn scaled(&self, probe: [f64; 2], scale: f64) -> [f64; 2] {
        [
            self.center[0] + (probe[0] - self.center[0]) * scale,
            self.center[1] + (probe[1] - self.center[1]) * scale,
        ]
    }

    fn distorted(&self, probe: [f64; 2], [k1, k2, k3]: [f64; 3]) -> [f64; 2] {
        let r = (probe[0] - self.center[0]).hypot(probe[1] - self.center[1]) / self.half_diagonal;
        let r2 = r * r;
        self.scaled(probe, 1.0 + k1 * r2 + k2 * r2 * r2 + k3 * r2 * r2 * r2)
    }

    fn distortion_errors(&self, k: [f64; 3], expected: &[[f64; 2]]) -> Vec<f64> {
        self.probes
            .iter()
            .zip(expected)
            .map(|(&probe, &want)| gap(self.distorted(probe, k), want))
            .collect()
    }

    fn tca_errors(&self, [red, blue]: [f64; 2], expected: &[[f64; 4]]) -> Vec<f64> {
        self.probes
            .iter()
            .zip(expected)
            .map(|(&probe, &[rx, ry, bx, by])| {
                gap(self.scaled(probe, red), [rx, ry]).max(gap(self.scaled(probe, blue), [bx, by]))
            })
            .collect()
    }
}

fn gap(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn gain_gap(ours: [f64; 3], theirs: [f32; 3]) -> f64 {
    (0..=VIGNETTING_SAMPLES)
        .map(|i| {
            let r2 = (f64::from(i) / f64::from(VIGNETTING_SAMPLES)).powi(2);
            let gain = |k: [f64; 3]| 1.0 + k[0] * r2 + k[1] * r2 * r2 + k[2] * r2 * r2 * r2;
            (gain(ours) - gain(theirs.map(f64::from))).abs()
        })
        .fold(0.0, f64::max)
}

fn synthetic_setting(crop: f32) -> Setting {
    Setting {
        focal: SYNTHETIC_FOCAL,
        aperture: None,
        distance: None,
        crop: Some(crop),
    }
}

fn synthetic_lens() -> Lens {
    lens(
        "synthetic",
        1.0,
        SYNTHETIC_ASPECT,
        [SYNTHETIC_FOCAL, SYNTHETIC_FOCAL],
    )
}

#[test]
fn synthetic_distortion_matches_lensfun() {
    let fixture = fixture();
    let frame = Frame::new(&fixture);
    for case in &fixture.synthetic.distortion {
        let model = Distortion::from(case.model);
        let lens = Lens {
            distortion: vec![Calibration {
                focal: SYNTHETIC_FOCAL,
                model,
            }],
            ..synthetic_lens()
        };
        let limit = match model {
            Distortion::Ptlens { .. } => 3.0,
            _ => 0.5,
        };
        let k = lens
            .corrections(&synthetic_setting(case.crop))
            .distortion
            .expect("distortion");
        let worst = frame
            .distortion_errors(k, &case.out)
            .into_iter()
            .fold(0.0, f64::max);
        assert!(worst <= limit, "{model:?} crop {}: {worst} px", case.crop);
    }
}

#[test]
fn synthetic_tca_matches_lensfun() {
    let fixture = fixture();
    let frame = Frame::new(&fixture);
    for case in &fixture.synthetic.tca {
        let model = Tca::from(case.model);
        let lens = Lens {
            tca: vec![Calibration {
                focal: SYNTHETIC_FOCAL,
                model,
            }],
            ..synthetic_lens()
        };
        let limit = match model {
            Tca::Linear { .. } => 0.05,
            Tca::Poly3 { .. } => 1.0,
        };
        let scales = lens.corrections(&synthetic_setting(1.0)).tca.expect("tca");
        let worst = frame
            .tca_errors(scales, &case.out)
            .into_iter()
            .fold(0.0, f64::max);
        assert!(worst <= limit, "{model:?}: {worst} px");
    }
}

struct Errors {
    name: &'static str,
    values: Vec<f64>,
}

impl Errors {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            values: Vec::new(),
        }
    }

    fn percentile(&self, fraction: f64) -> f64 {
        let mut sorted = self.values.clone();
        sorted.sort_by(f64::total_cmp);
        let index = ((sorted.len() - 1) as f64 * fraction).round() as usize;
        sorted[index]
    }

    fn check(&self, minimum: usize, median: f64, p99: f64, max: f64) {
        let report = format!(
            "{}: {} samples, median {:.4}, p99 {:.4}, max {:.4}",
            self.name,
            self.values.len(),
            self.percentile(0.5),
            self.percentile(0.99),
            self.percentile(1.0)
        );
        println!("{report}");
        assert!(self.values.len() >= minimum, "{report}");
        assert!(self.percentile(0.5) <= median, "{report}");
        assert!(self.percentile(0.99) <= p99, "{report}");
        assert!(self.percentile(1.0) <= max, "{report}");
    }
}

#[test]
fn bundled_lenses_match_lensfun() {
    let fixture = fixture();
    let frame = Frame::new(&fixture);
    let mut distortion = Errors::new("distortion px");
    let mut tca = Errors::new("tca px");
    let mut vignetting = Errors::new("vignetting gain");
    let mut mismatched = Vec::new();
    for fixture_lens in &fixture.lenses {
        let lens = fixture_lens.lens();
        for case in &fixture_lens.cases {
            let setting = Setting {
                focal: case.focal,
                aperture: None,
                distance: None,
                crop: Some(lens.crop),
            };
            let ours = lens.corrections(&setting);
            match (ours.distortion, &case.distortion) {
                (Some(k), Some(expected)) => distortion
                    .values
                    .extend(frame.distortion_errors(k, expected)),
                (None, None) => {}
                _ => mismatched.push(format!(
                    "{} distortion at {}",
                    lens.model.primary, case.focal
                )),
            }
            match (ours.tca, &case.tca) {
                (Some(scales), Some(expected)) => {
                    tca.values.extend(frame.tca_errors(scales, expected))
                }
                (None, None) => {}
                _ => mismatched.push(format!("{} tca at {}", lens.model.primary, case.focal)),
            }
            for query in &case.vignetting {
                let ours = lens
                    .corrections(&Setting {
                        aperture: Some(query.aperture),
                        distance: Some(query.distance),
                        ..setting
                    })
                    .vignetting;
                match (ours, query.k) {
                    (Some(ours), Some(theirs)) => vignetting.values.push(gain_gap(ours, theirs)),
                    (None, None) => {}
                    _ => mismatched.push(format!(
                        "{} vignetting at {} f/{} {} m",
                        lens.model.primary, case.focal, query.aperture, query.distance
                    )),
                }
            }
        }
    }
    assert!(mismatched.is_empty(), "{mismatched:#?}");
    distortion.check(600, 0.5, 6.0, 8.0);
    tca.check(290, 0.05, 1.0, 2.0);
    vignetting.check(100, 0.001, 0.005, 0.01);
}

type FocalComparison<'a> = (&'a str, [f32; 2], Option<[f32; 2]>);

#[test]
fn guessed_focal_ranges_match_lensfun() {
    let fixture = fixture();
    let catalog = Catalog::bundled();
    let compared: Vec<FocalComparison> = fixture
        .lenses
        .iter()
        .filter_map(|theirs| {
            let ours = catalog
                .lenses()
                .iter()
                .find(|lens| lens.model.primary == theirs.model)?;
            Some((
                theirs.model.as_str(),
                theirs.focal_range,
                ours.focal.map(|focal| [focal.min, focal.max]),
            ))
        })
        .collect();
    let differing: Vec<String> = compared
        .iter()
        .filter(|(_, theirs, ours)| *ours != Some(*theirs))
        .map(|(model, theirs, ours)| format!("{model}: lensfun {theirs:?}, ours {ours:?}"))
        .collect();
    assert!(compared.len() >= 50, "{} lenses compared", compared.len());
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}
