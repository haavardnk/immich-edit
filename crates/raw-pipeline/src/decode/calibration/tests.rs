use super::*;
use rawler::camera_profile::CameraProfile;
use rawler::decoders::Camera;
use rawler::imgop::xyz::{CIE_1931_TRISTIMULUS_A, CIE_1931_TRISTIMULUS_D65};
use rawler::rawimage::{BlackLevel, RawImageData, RawPhotometricInterpretation, WhiteLevel};
use std::collections::HashMap;

const MATRIX: [f32; 9] = [
    0.6515, -0.0927, -0.0634, -0.4068, 1.1151, 0.3359, -0.0641, 0.1839, 0.7328,
];

fn matrices(illuminants: &[(Illuminant, Vec<f32>)]) -> CameraMatrices {
    let mut raw = RawImage::new_with_data(
        Camera::default(),
        RawImageData::Integer(vec![0; 12]),
        6,
        2,
        3,
        [1.0; 4],
        RawPhotometricInterpretation::LinearRaw,
        Some(BlackLevel::zero(1, 1, 3)),
        Some(WhiteLevel::new_bits(16, 3)),
        false,
    );
    let catalog: HashMap<Illuminant, Vec<f32>> = illuminants.iter().cloned().collect();
    raw.camera_profiles = CameraProfile::from_catalog(&catalog, &HashMap::new())
        .into_iter()
        .collect();
    CameraMatrices::of(&raw)
}

fn neutral(matrix: &XyzToCam, white: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|row| matrix[row].iter().zip(white).map(|(m, w)| m * w).sum())
}

#[test]
fn a_tungsten_matrix_keeps_its_neutral_under_d65() {
    let matrices = matrices(&[(Illuminant::A, MATRIX.to_vec())]);
    let measured = neutral(&matrices.by_cct[0].1, CIE_1931_TRISTIMULUS_A);
    let adapted = neutral(&matrices.xyz_to_cam, CIE_1931_TRISTIMULUS_D65);
    for (a, b) in measured.iter().zip(adapted) {
        assert!((a - b).abs() < 1e-4, "{measured:?} became {adapted:?}");
    }
}

#[test]
fn d65_is_used_as_measured_and_matrices_sort_by_temperature() {
    let tungsten = MATRIX.map(|v| v * 0.5).to_vec();
    let matrices = matrices(&[
        (Illuminant::D65, MATRIX.to_vec()),
        (Illuminant::A, tungsten),
    ]);
    assert_eq!(matrices.xyz_to_cam, rows(&MATRIX));
    let ccts: Vec<f32> = matrices.by_cct.iter().map(|(cct, _)| *cct).collect();
    assert_eq!(ccts, [2856.0, 6504.0]);
}

#[test]
fn an_unknown_illuminant_or_no_matrix_leaves_the_matrix_empty() {
    let unknown = matrices(&[(Illuminant::Unknown, MATRIX.to_vec())]);
    assert_eq!(unknown.xyz_to_cam, XyzToCam::default());
    assert_eq!(unknown.by_cct.len(), 1);
    assert!(matrices(&[]).by_cct.is_empty());
}
