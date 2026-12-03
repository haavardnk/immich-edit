use crate::model::{FocalRange, Lens, Vignetting};

const IDW_POWER: f64 = 3.5;
const EXACT: f64 = 1e-4;
const REACH: f64 = 1.0;
const APERTURE_SCALE: f64 = 4.0;
const DISTANCE_SCALE: f64 = 0.1;

pub(super) fn interpolate(
    lens: &Lens,
    focal: f32,
    aperture: f32,
    distance: Option<f32>,
) -> Option<[f64; 3]> {
    let calibrations = &lens.vignetting;
    let aperture = clamp(aperture, calibrations.iter().map(|c| c.aperture))?;
    let distances = calibrations.iter().map(|c| c.distance);
    let distance = match distance {
        Some(distance) => clamp(distance, distances)?,
        None => distances.max_by(f32::total_cmp)?,
    };
    let range = lens.focal.unwrap_or(FocalRange {
        min: focal,
        max: focal,
    });
    let query = point(range, focal, aperture, distance);
    let mut weighted = [0.0; 3];
    let mut total = 0.0;
    let mut nearest = f64::MAX;
    for calibration in calibrations {
        let gap = gap(query, calibration_point(range, calibration));
        if gap < EXACT {
            return Some(calibration.k.map(f64::from));
        }
        nearest = nearest.min(gap);
        let weight = gap.powf(-IDW_POWER);
        for (sum, k) in weighted.iter_mut().zip(calibration.k) {
            *sum += weight * f64::from(k);
        }
        total += weight;
    }
    (nearest <= REACH).then(|| weighted.map(|sum| sum / total))
}

fn clamp(value: f32, calibrated: impl Iterator<Item = f32> + Clone) -> Option<f32> {
    let low = calibrated.clone().min_by(f32::total_cmp)?;
    let high = calibrated.max_by(f32::total_cmp)?;
    Some(value.clamp(low, high))
}

fn calibration_point(range: FocalRange, calibration: &Vignetting) -> [f64; 3] {
    point(
        range,
        calibration.focal,
        calibration.aperture,
        calibration.distance,
    )
}

fn point(range: FocalRange, focal: f32, aperture: f32, distance: f32) -> [f64; 3] {
    let span = f64::from(range.max - range.min);
    let offset = f64::from(focal - range.min);
    [
        if span == 0.0 { offset } else { offset / span },
        APERTURE_SCALE / f64::from(aperture),
        DISTANCE_SCALE / f64::from(distance),
    ]
}

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>()
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Localized;

    fn lens(vignetting: Vec<Vignetting>) -> Lens {
        Lens {
            maker: Localized::new("Test"),
            model: Localized::new("Test 50mm f/1.8"),
            mounts: Vec::new(),
            focal: Some(FocalRange {
                min: 50.0,
                max: 50.0,
            }),
            aperture: Some(1.8),
            crop: 1.0,
            aspect: 1.5,
            distortion: Vec::new(),
            tca: Vec::new(),
            vignetting,
        }
    }

    fn sample(aperture: f32, distance: f32, k1: f32) -> Vignetting {
        Vignetting {
            focal: 50.0,
            aperture,
            distance,
            k: [k1, 0.0, 0.0],
        }
    }

    #[test]
    fn unknown_distance_uses_the_farthest_calibration() {
        let macro_lens = lens(vec![sample(2.8, 0.3, -0.2), sample(2.8, 1000.0, -0.6)]);
        assert_eq!(
            interpolate(&macro_lens, 50.0, 2.8, None),
            Some([-0.6f32 as f64, 0.0, 0.0])
        );
        let near = interpolate(&macro_lens, 50.0, 2.8, Some(0.3)).unwrap();
        assert_eq!(near[0], f64::from(-0.2f32));
    }

    #[test]
    fn settings_outside_the_calibration_clamp_into_it() {
        let lens = lens(vec![sample(1.8, 10.0, -0.8), sample(8.0, 10.0, -0.1)]);
        let stopped_down = interpolate(&lens, 50.0, 22.0, Some(10.0)).unwrap();
        assert_eq!(stopped_down[0], f64::from(-0.1f32));
        let close = interpolate(&lens, 50.0, 1.8, Some(0.2)).unwrap();
        assert_eq!(close[0], f64::from(-0.8f32));
    }

    #[test]
    fn far_calibrations_are_out_of_reach() {
        let lens = lens(vec![sample(1.8, 10.0, -0.8)]);
        assert!(interpolate(&lens, 200.0, 1.8, Some(10.0)).is_none());
        assert!(interpolate(&lens, 50.0, 1.8, None).is_some());
    }
}
