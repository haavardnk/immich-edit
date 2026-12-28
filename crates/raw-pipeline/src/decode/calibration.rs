use crate::color::dcp_illuminant_cct;
use rawler::RawImage;
use rawler::camera_profile::D65_PREFERENCE;
use rawler::imgop::chromatic_adaption::adapt_xyz2cam_bradford;
use rawler::imgop::xyz::Illuminant;

type XyzToCam = [[f32; 3]; 4];

#[derive(Default)]
pub(super) struct CameraMatrices {
    pub xyz_to_cam: XyzToCam,
    pub by_cct: Vec<(f32, XyzToCam)>,
}

impl CameraMatrices {
    pub(super) fn of(raw: &RawImage) -> Self {
        let slots: Vec<(Illuminant, XyzToCam)> = raw
            .calibration_slots(0)
            .iter()
            .map(|slot| (slot.illuminant, rows(slot.color_matrix)))
            .collect();
        let xyz_to_cam = D65_PREFERENCE
            .iter()
            .find_map(|wanted| slots.iter().find(|(illuminant, _)| illuminant == wanted))
            .map(|(illuminant, matrix)| match illuminant {
                Illuminant::D65 => *matrix,
                other => adapt_xyz2cam_bradford(other, &Illuminant::D65, matrix),
            })
            .unwrap_or_default();
        let mut by_cct: Vec<(f32, XyzToCam)> = slots
            .into_iter()
            .map(|(illuminant, matrix)| (dcp_illuminant_cct(illuminant.into()), matrix))
            .collect();
        by_cct.sort_by(|a, b| a.0.total_cmp(&b.0));
        Self { xyz_to_cam, by_cct }
    }
}

fn rows(flat: &[f32]) -> XyzToCam {
    let mut matrix = XyzToCam::default();
    matrix
        .iter_mut()
        .zip(flat.as_chunks::<3>().0)
        .for_each(|(row, values)| *row = *values);
    matrix
}

#[cfg(test)]
mod tests;
