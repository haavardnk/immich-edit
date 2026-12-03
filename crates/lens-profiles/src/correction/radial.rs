use super::spline;
use crate::model::{Calibration, Distortion, Tca};

const FIT_SAMPLES: u32 = 20;
const SINGULAR: f64 = 1e-18;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Radial {
    Ptlens([f64; 3]),
    Poly5([f64; 2]),
}

impl Radial {
    fn new(model: Distortion) -> Self {
        match model {
            Distortion::Poly3 { k1 } => Self::Ptlens([0.0, f64::from(k1), 0.0]),
            Distortion::Ptlens { a, b, c } => {
                Self::Ptlens([f64::from(a), f64::from(b), f64::from(c)])
            }
            Distortion::Poly5 { k1, k2 } => Self::Poly5([f64::from(k1), f64::from(k2)]),
        }
    }

    fn scaled(self, factor: f64) -> Self {
        match self {
            Self::Ptlens(terms) => Self::Ptlens(terms.map(|term| term * factor)),
            Self::Poly5(terms) => Self::Poly5(terms.map(|term| term * factor)),
        }
    }

    fn plus(self, other: Self) -> Option<Self> {
        match (self, other) {
            (Self::Ptlens(a), Self::Ptlens(b)) => {
                Some(Self::Ptlens([a[0] + b[0], a[1] + b[1], a[2] + b[2]]))
            }
            (Self::Poly5(a), Self::Poly5(b)) => Some(Self::Poly5([a[0] + b[0], a[1] + b[1]])),
            _ => None,
        }
    }

    fn deviation(self, r: f64) -> f64 {
        match self {
            Self::Ptlens([a, b, c]) => {
                let d = 1.0 - a - b - c;
                a / d.powi(4) * r.powi(3) + b / d.powi(3) * r * r + c / d.powi(2) * r
            }
            Self::Poly5([k1, k2]) => k1 * r * r + k2 * r.powi(4),
        }
    }
}

pub(super) struct DistortionCurve(Vec<(f64, Radial)>);

pub(super) fn distortion(
    calibrations: &[Calibration<Distortion>],
    focal: f32,
) -> Option<DistortionCurve> {
    let parts: Vec<(f64, Radial)> = spline::blend(calibrations, focal)
        .into_iter()
        .map(|(weight, calibration)| {
            let scale = f64::from(calibration.focal / focal);
            (weight, Radial::new(calibration.model).scaled(scale))
        })
        .collect();
    if parts.is_empty() {
        return None;
    }
    let merged = parts
        .iter()
        .map(|&(weight, model)| Some(model.scaled(weight)))
        .reduce(|sum, model| sum?.plus(model?))
        .flatten();
    Some(DistortionCurve(match merged {
        Some(model) => vec![(1.0, model)],
        None => parts,
    }))
}

impl DistortionCurve {
    fn deviation(&self, r: f64) -> f64 {
        self.0
            .iter()
            .map(|&(weight, model)| weight * model.deviation(r))
            .sum()
    }

    pub(super) fn fit(&self, corner: f64) -> Option<[f64; 3]> {
        let mut normal = [[0.0; 3]; 3];
        let mut rhs = [0.0; 3];
        for r in fit_radii() {
            let r2 = r * r;
            let basis = [r2, r2 * r2, r2 * r2 * r2];
            let target = self.deviation(r * corner);
            for (row, &across) in normal.iter_mut().zip(&basis) {
                for (cell, &down) in row.iter_mut().zip(&basis) {
                    *cell += r2 * across * down;
                }
            }
            for (cell, &across) in rhs.iter_mut().zip(&basis) {
                *cell += r2 * across * target;
            }
        }
        solve(normal, rhs)
    }
}

pub(super) struct TcaCurve {
    red: [f64; 3],
    blue: [f64; 3],
}

pub(super) fn tca(calibrations: &[Calibration<Tca>], focal: f32) -> Option<TcaCurve> {
    let parts = spline::blend(calibrations, focal);
    if parts.is_empty() {
        return None;
    }
    let mut curve = TcaCurve {
        red: [0.0; 3],
        blue: [0.0; 3],
    };
    for (weight, calibration) in parts {
        let radial = weight * f64::from(calibration.focal / focal);
        let scales = [weight, radial, radial];
        let (red, blue) = channels(calibration.model);
        for ((sum, term), scale) in curve.red.iter_mut().zip(red).zip(scales) {
            *sum += f64::from(term) * scale;
        }
        for ((sum, term), scale) in curve.blue.iter_mut().zip(blue).zip(scales) {
            *sum += f64::from(term) * scale;
        }
    }
    Some(curve)
}

fn channels(model: Tca) -> ([f32; 3], [f32; 3]) {
    match model {
        Tca::Linear { kr, kb } => ([kr, 0.0, 0.0], [kb, 0.0, 0.0]),
        Tca::Poly3 { red, blue } => (red, blue),
    }
}

impl TcaCurve {
    pub(super) fn scales(&self, corner: f64) -> [f64; 2] {
        [mean_scale(self.red, corner), mean_scale(self.blue, corner)]
    }
}

fn mean_scale([v, c, b]: [f64; 3], corner: f64) -> f64 {
    let (weighted, total) = fit_radii().fold((0.0, 0.0), |(weighted, total), r| {
        let radius = r * corner;
        let weight = r * r;
        (
            weighted + weight * (v + c * radius + b * radius * radius),
            total + weight,
        )
    });
    weighted / total
}

fn fit_radii() -> impl Iterator<Item = f64> {
    (1..=FIT_SAMPLES).map(|i| f64::from(i) / f64::from(FIT_SAMPLES))
}

fn solve(a: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = determinant(a);
    if det.abs() < SINGULAR {
        return None;
    }
    Some([0, 1, 2].map(|column| {
        let mut replaced = a;
        for (row, value) in replaced.iter_mut().zip(b) {
            row[column] = value;
        }
        determinant(replaced) / det
    }))
}

fn determinant(m: [[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calibration<M>(focal: f32, model: M) -> Calibration<M> {
        Calibration { focal, model }
    }

    #[test]
    fn poly5_fits_exactly() {
        let curve = distortion(
            &[calibration(
                24.0,
                Distortion::Poly5 {
                    k1: 0.02,
                    k2: -0.005,
                },
            )],
            24.0,
        )
        .unwrap();
        let [k1, k2, k3] = curve.fit(1.0).unwrap();
        assert!((k1 - 0.02).abs() < 1e-6, "{k1}");
        assert!((k2 + 0.005).abs() < 1e-6, "{k2}");
        assert!(k3.abs() < 1e-6, "{k3}");
    }

    #[test]
    fn poly3_is_ptlens_with_only_b() {
        let poly3 = Radial::new(Distortion::Poly3 { k1: -0.03 });
        let ptlens = Radial::new(Distortion::Ptlens {
            a: 0.0,
            b: -0.03,
            c: 0.0,
        });
        assert_eq!(poly3, ptlens);
        let expected = -0.03 / 1.03f64.powi(3) * 0.25;
        assert!((poly3.deviation(0.5) - expected).abs() < 1e-7);
    }

    #[test]
    fn same_family_interpolates_coefficients_and_mixed_blends_curves() {
        let same = [
            calibration(20.0, Distortion::Poly3 { k1: -0.02 }),
            calibration(
                40.0,
                Distortion::Ptlens {
                    a: 0.0,
                    b: 0.01,
                    c: 0.0,
                },
            ),
        ];
        let curve = distortion(&same, 30.0).unwrap();
        assert_eq!(curve.0.len(), 1);
        let mixed = [
            calibration(20.0, Distortion::Poly3 { k1: -0.02 }),
            calibration(40.0, Distortion::Poly5 { k1: 0.01, k2: 0.0 }),
        ];
        let curve = distortion(&mixed, 30.0).unwrap();
        assert_eq!(curve.0.len(), 2);
        let low = Radial::new(mixed[0].model).scaled(20.0 / 30.0);
        let high = Radial::new(mixed[1].model).scaled(40.0 / 30.0);
        let expected = 0.5 * low.deviation(1.0) + 0.5 * high.deviation(1.0);
        assert!((curve.deviation(1.0) - expected).abs() < 1e-9);
    }

    #[test]
    fn linear_tca_is_its_scale_and_mixes_with_poly3() {
        let linear = calibration(
            24.0,
            Tca::Linear {
                kr: 1.002,
                kb: 0.998,
            },
        );
        let [red, blue] = tca(&[linear], 24.0).unwrap().scales(1.8);
        assert!((red - 1.002).abs() < 1e-6 && (blue - 0.998).abs() < 1e-6);
        let poly3 = calibration(
            48.0,
            Tca::Poly3 {
                red: [1.0, 0.0, 0.0004],
                blue: [1.0, 0.0, 0.0],
            },
        );
        let mixed = tca(&[linear, poly3], 36.0).unwrap();
        assert!((mixed.red[0] - 1.001).abs() < 1e-6);
        assert!((mixed.red[2] - 0.5 * 0.0004 * 48.0 / 36.0).abs() < 1e-9);
    }
}
