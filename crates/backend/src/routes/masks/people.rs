use ml::{BakeParams, UnitBox};

use super::{map_segment_err, scene_render};
use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::routes::faces::{FaceBox, LabelledFace, labelled_faces};
use crate::services::mask_scene::SceneImage;
use crate::services::person_mask::PersonTarget;
use crate::services::segment::MaskResult;
use crate::state::AppState;

const ASPECT_TOLERANCE: f64 = 0.02;

pub(super) async fn generate(
    state: &AppState,
    ctx: &AuthCtx,
    asset_id: AssetKey,
    face_id: Option<&str>,
    params: BakeParams,
) -> Result<MaskResult, AppError> {
    let catalog_id = state
        .segment
        .ready_for_people()
        .await
        .map_err(map_segment_err)?;
    let face = match face_id {
        Some(face_id) => Some(find_face(ctx, asset_id, face_id).await?),
        None => None,
    };

    let SceneImage {
        rgb8,
        width,
        height,
    } = scene_render(state, ctx, asset_id).await?;
    let target = match face {
        Some(face) => PersonTarget::Face(face_to_scene(&face.area, width, height)?),
        None => PersonTarget::Everyone,
    };
    state
        .segment
        .generate_people(catalog_id, rgb8, width, height, params, target)
        .await
        .map_err(map_segment_err)
}

pub(super) async fn find_face(
    ctx: &AuthCtx,
    asset_id: AssetKey,
    face_id: &str,
) -> Result<LabelledFace, AppError> {
    labelled_faces(&ctx.immich, asset_id.source())
        .await?
        .into_iter()
        .find(|face| !face.hidden && face.face_id == face_id)
        .ok_or_else(|| AppError::BadRequest("unknown face".into()))
}

pub(super) fn face_to_scene(face: &FaceBox, width: u32, height: u32) -> Result<UnitBox, AppError> {
    let mismatch = || AppError::BadRequest("face positions do not match this photo".into());
    if width == 0 || height == 0 || face.source_w == 0 || face.source_h == 0 {
        return Err(mismatch());
    }
    let face_aspect = f64::from(face.source_w) / f64::from(face.source_h);
    let scene_aspect = f64::from(width) / f64::from(height);
    if ((face_aspect - scene_aspect) / scene_aspect).abs() > ASPECT_TOLERANCE {
        return Err(mismatch());
    }
    Ok(UnitBox {
        x0: face.x,
        y0: face.y,
        x1: (face.x + face.w).min(1.0),
        y1: (face.y + face.h).min(1.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(source_w: u32, source_h: u32, x: f32, y: f32, w: f32, h: f32) -> FaceBox {
        FaceBox {
            source_w,
            source_h,
            x,
            y,
            w,
            h,
        }
    }

    #[test]
    fn a_face_box_keeps_its_place_in_a_scene_of_the_same_shape() {
        let area = face_to_scene(&face(4000, 3000, 0.25, 0.5, 0.25, 0.5), 2048, 1536).unwrap();
        assert_eq!(
            area,
            UnitBox {
                x0: 0.25,
                y0: 0.5,
                x1: 0.5,
                y1: 1.0,
            }
        );
    }

    #[test]
    fn a_face_from_a_differently_shaped_image_is_rejected() {
        assert!(face_to_scene(&face(1616, 1080, 0.1, 0.1, 0.1, 0.1), 2048, 1366).is_ok());
        let err = face_to_scene(&face(1920, 1080, 0.1, 0.1, 0.1, 0.1), 2048, 1366).unwrap_err();
        assert!(
            matches!(err, AppError::BadRequest(m) if m == "face positions do not match this photo")
        );
        assert!(face_to_scene(&face(3000, 4000, 0.1, 0.1, 0.1, 0.1), 2048, 1536).is_err());
    }
}
