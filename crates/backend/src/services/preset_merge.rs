use raw_pipeline::edits::Edits;
use uuid::Uuid;

use crate::error::AppError;
use crate::immich::ImmichClient;
use crate::immich::dto::AssetDetail;
use crate::services::dcp_store::DcpStore;
use crate::services::edit_merge::merge_edits;
use crate::services::edits_store::PresetRecord;
use crate::services::lens_refit::refit_lens;
use crate::services::render::RenderIdentity;
use crate::state::AppState;

pub struct PresetTarget<'a> {
    pub identity: RenderIdentity,
    pub immich: &'a ImmichClient,
    pub source: Uuid,
    pub known: Option<&'a AssetDetail>,
}

pub async fn merge_preset(
    state: &AppState,
    target: PresetTarget<'_>,
    current: Edits,
    preset: &PresetRecord,
    amount: f64,
) -> Result<Edits, AppError> {
    let look = preset.manifest.to_edits().with_look_amount(amount);
    let mut tools = preset.tools;
    let picked = look.color.dcp.referenced_profile_id().filter(|_| tools.dcp);
    if !tools.lens && picked.is_none() {
        return Ok(merge_edits(current, look, tools));
    }
    let fetched;
    let asset = match target.known {
        Some(asset) => asset,
        None => {
            fetched = target.immich.asset(target.source).await?;
            &fetched
        }
    };
    if let Some(id) = picked {
        tools.dcp = profile_fits(&state.dcp, &id, asset).await?;
    }
    let mut merged = merge_edits(current, look, tools);
    if tools.lens {
        merged.lens = refit_lens(&state.render, target.identity, asset, merged.lens).await;
    }
    Ok(merged)
}

async fn profile_fits(dcp: &DcpStore, id: &str, asset: &AssetDetail) -> Result<bool, AppError> {
    let exif = asset.exif_info.as_ref();
    Ok(dcp
        .fits_exif(
            id,
            exif.and_then(|e| e.make.as_deref()),
            exif.and_then(|e| e.model.as_deref()),
        )
        .await?)
}
