use crate::model::Lens;

mod radial;
mod spline;
mod vignetting;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    pub focal: f32,
    pub aperture: Option<f32>,
    pub distance: Option<f32>,
    pub crop: Option<f32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Corrections {
    pub distortion: Option<[f64; 3]>,
    pub tca: Option<[f64; 2]>,
    pub vignetting: Option<[f64; 3]>,
}

impl Lens {
    pub fn corrections(&self, setting: &Setting) -> Corrections {
        let image_crop = setting.crop.filter(|crop| *crop > 0.0).unwrap_or(self.crop);
        let crop_ratio = f64::from(self.crop / image_crop);
        let corner = crop_ratio * f64::from(self.aspect).hypot(1.0);
        Corrections {
            distortion: radial::distortion(&self.distortion, setting.focal)
                .and_then(|curve| curve.fit(corner)),
            tca: radial::tca(&self.tca, setting.focal).map(|curve| curve.scales(corner)),
            vignetting: setting
                .aperture
                .and_then(|aperture| {
                    vignetting::interpolate(self, setting.focal, aperture, setting.distance)
                })
                .map(|k| {
                    let r2 = crop_ratio * crop_ratio;
                    [k[0] * r2, k[1] * r2 * r2, k[2] * r2 * r2 * r2]
                }),
        }
    }
}
