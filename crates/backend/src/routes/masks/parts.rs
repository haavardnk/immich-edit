use ml::BakeParams;
use ml::catalog::PartRegion;

use super::people::{face_to_scene, find_face};
use super::{map_segment_err, scene_render};
use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::routes::faces::labelled_faces;
use crate::services::embedding_cache::EmbeddingKey;
use crate::services::mask_scene::SceneImage;
use crate::services::part_mask::PartScope;
use crate::services::segment::{MaskResult, PartsRequest};
use crate::state::AppState;

pub(super) async fn generate(
    state: &AppState,
    ctx: &AuthCtx,
    asset_id: AssetKey,
    class: Option<&str>,
    face_id: Option<&str>,
    params: BakeParams,
) -> Result<MaskResult, AppError> {
    let class = class.ok_or_else(|| AppError::BadRequest("parts masks need a class".into()))?;
    let ready = state
        .segment
        .ready_for_parts(class)
        .await
        .map_err(map_segment_err)?;
    let face = match face_id {
        Some(face_id) => Some(find_face(ctx, asset_id, face_id).await?),
        None => None,
    };
    let everyone = match (&face, ready.part.region) {
        (None, PartRegion::Face) => labelled_faces(&ctx.immich, asset_id.source()).await?,
        _ => Vec::new(),
    };

    let SceneImage {
        rgb8,
        width,
        height,
    } = scene_render(state, ctx, asset_id).await?;
    let scope = match face {
        Some(face) => PartScope::Person {
            face: face_to_scene(&face.area, width, height)?,
        },
        None => PartScope::Everyone {
            faces: everyone
                .iter()
                .filter_map(|f| face_to_scene(&f.area, width, height).ok())
                .collect(),
        },
    };
    let scene = EmbeddingKey {
        server_epoch: ctx.server_epoch,
        owner: ctx.owner,
        asset_id,
        width,
        height,
    };
    state
        .segment
        .generate_parts(PartsRequest {
            ready,
            scope,
            scene,
            rgb8,
            params,
        })
        .await
        .map_err(map_segment_err)
}
