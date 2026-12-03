use crate::model::{FocalRange, Lens};
use crate::names::{converted, focal_range, max_aperture};

pub(super) fn fill(lens: &mut Lens) {
    if lens.focal.is_none() {
        lens.focal = named(lens, focal_range)
            .map(|(min, max)| FocalRange { min, max })
            .or_else(|| calibrated_focals(lens));
    }
    if lens.aperture.is_none() {
        lens.aperture = named(lens, max_aperture).or_else(|| {
            lens.vignetting
                .iter()
                .map(|calibration| calibration.aperture)
                .min_by(f32::total_cmp)
        });
    }
}

fn named<T>(lens: &Lens, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
    lens.model
        .all()
        .filter(|name| !converted(name))
        .find_map(parse)
}

fn calibrated_focals(lens: &Lens) -> Option<FocalRange> {
    let focals = lens
        .distortion
        .iter()
        .map(|calibration| calibration.focal)
        .chain(lens.tca.iter().map(|calibration| calibration.focal))
        .chain(lens.vignetting.iter().map(|calibration| calibration.focal));
    focals.fold(None, |range, focal| {
        Some(match range {
            None => FocalRange {
                min: focal,
                max: focal,
            },
            Some(FocalRange { min, max }) => FocalRange {
                min: min.min(focal),
                max: max.max(focal),
            },
        })
    })
}
