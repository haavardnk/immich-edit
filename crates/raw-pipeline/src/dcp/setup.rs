use std::sync::Arc;

use crate::color::{CameraWhite, SceneWhite};
use crate::dcp::DcpProfile;
use crate::edits::Edits;
use crate::frame::FrameMeta;
use crate::math::scale_matrix;
use crate::ops::ResolvedDcp;

pub struct DcpSetup {
    pub cam_to_srgb: [[f32; 3]; 3],
    pub file_gain: f32,
    pub resolved: Option<Arc<ResolvedDcp>>,
    pub white: SceneWhite,
}

pub fn resolve(meta: &FrameMeta, edits: &Edits, profile: Option<&DcpProfile>) -> DcpSetup {
    let file_gain = meta.baseline_ev.exp2();
    let dcp_active = meta.is_raw && edits.color.dcp.is_active() && profile.is_some();
    if let Some(profile) = profile.filter(|_| dcp_active) {
        let camera = CameraWhite::from_dcp(profile, edits.color.dcp.illuminant, meta.wb_coeffs);
        let weight = camera.weight_at(&edits.basic.white_balance);
        let resolved =
            crate::ops::resolve_dcp(profile, &edits.color.dcp, weight).with_gain(file_gain);
        return DcpSetup {
            cam_to_srgb: scale_matrix(camera.cam_to_srgb(), resolved.baseline_gain),
            file_gain,
            resolved: Some(Arc::new(resolved)),
            white: SceneWhite::Camera(camera),
        };
    }

    let white = matrix_white(meta);
    let resolved = if meta.is_scene_linear() && !edits.color.dcp.is_flat() {
        Some(Arc::new(ResolvedDcp::default_color().with_gain(file_gain)))
    } else {
        None
    };
    DcpSetup {
        cam_to_srgb: scale_matrix(white.cam_to_srgb(), file_gain),
        file_gain,
        resolved,
        white,
    }
}

pub(crate) fn matrix_white(meta: &FrameMeta) -> SceneWhite {
    if !meta.is_raw {
        return SceneWhite::Display;
    }
    CameraWhite::from_matrices(&meta.color_matrices, meta.xyz_to_cam, meta.wb_coeffs)
        .map_or(SceneWhite::Display, SceneWhite::Camera)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(baseline_ev: f32) -> FrameMeta {
        FrameMeta {
            width: 1,
            height: 1,
            wb_coeffs: [1.0; 4],
            xyz_to_cam: [[0.0; 3]; 4],
            color_matrices: Vec::new(),
            orientation: (false, false, false),
            is_raw: true,
            capture_sigma: None,
            baseline_ev,
            model: String::new(),
            source_hdr: None,
        }
    }

    #[test]
    fn the_file_exposure_scales_every_mode_without_a_profile() {
        for mode in [crate::edits::DcpMode::Off, crate::edits::DcpMode::Flat] {
            let mut edits = Edits::default();
            edits.color.dcp.mode = mode;
            let plain = resolve(&meta(0.0), &edits, None).cam_to_srgb;
            let lifted = resolve(&meta(1.0), &edits, None).cam_to_srgb;
            assert_eq!(lifted, scale_matrix(plain, 2.0));
        }
    }

    #[test]
    fn the_file_exposure_stacks_on_the_profile_offset() {
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let profile = DcpProfile {
            name: None,
            copyright: None,
            unique_camera_model: None,
            calibration_illuminant1: 21,
            calibration_illuminant2: None,
            color_matrix1: identity,
            color_matrix2: None,
            forward_matrix1: None,
            forward_matrix2: None,
            huesatmap1: None,
            huesatmap2: None,
            look_table: None,
            tone_curve: None,
            baseline_exposure_offset: -0.5,
            default_black_render: 0,
            embed_policy: 0,
        };
        let mut edits = Edits::default();
        let gain = |edits: &Edits| {
            let setup = resolve(&meta(1.5), edits, Some(&profile));
            setup.resolved.unwrap().baseline_gain
        };
        assert!((gain(&edits) - 2.0).abs() < 1e-6);
        edits.color.dcp.use_baseline_exposure = false;
        assert!((gain(&edits) - 1.5f32.exp2()).abs() < 1e-6);
    }
}
