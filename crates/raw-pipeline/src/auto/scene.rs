use crate::frame::RawFrame;
use crate::math::smoothstep;
use crate::metadata::Shot;

const NIGHT_EV: f32 = 0.0;
const DUSK_EV: f32 = 5.0;

pub(super) fn exposure_value(frame: &RawFrame) -> Option<f64> {
    let shot = Shot::read(frame.exif.as_ref()?);
    let (time, aperture, iso) = (shot.exposure_time?, shot.f_number?, shot.iso?);
    Some((aperture * aperture / time).log2() - (iso / 100.0).log2())
}

pub(super) fn night(scene_ev: Option<f64>) -> f64 {
    scene_ev.map_or(0.0, |ev| {
        1.0 - f64::from(smoothstep(NIGHT_EV, DUSK_EV, ev as f32))
    })
}
