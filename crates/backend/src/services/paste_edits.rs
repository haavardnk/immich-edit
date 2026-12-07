use raw_pipeline::edit_manifest::EditManifest;
use serde::Deserialize;

use crate::asset_key::AssetKey;
use crate::lens_profile;
use crate::services::edit_merge::{MergeSections, merge_edits};
use crate::services::edits_store::EditWrite;
use crate::services::job_runner::{ItemOutcome, JobItemError};
use crate::services::job_store::JobRecord;
use crate::services::render::RenderIdentity;
use crate::state::AppState;

pub const PASTE_EDITS_KIND: &str = "paste_edits";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasteEditsParams {
    pub manifest: EditManifest,
    #[serde(default = "MergeSections::paste_default")]
    pub tools: MergeSections,
}

pub async fn run_paste_edits_item(
    state: &AppState,
    job: &JobRecord,
    asset_id: AssetKey,
) -> ItemOutcome {
    let params: PasteEditsParams = serde_json::from_value(job.params.clone())
        .map_err(|e| JobItemError::msg(format!("invalid paste edits params: {e}")))?;
    let current = state
        .edits
        .get_edits_or_default(job.user_id, asset_id)
        .await?;
    let mut merged = merge_edits(current, params.manifest.to_edits(), params.tools);
    let immich = crate::services::export::job_immich(state, job).await?;
    let asset = immich.asset(asset_id.source()).await?;
    asset.ensure_developable()?;
    if params.tools.lens {
        let identity = RenderIdentity {
            owner: job.user_id,
            server_epoch: job.server_epoch,
        };
        let frame = state.render.cached_frame(identity, asset_id.source()).await;
        let raw = frame.as_deref().and_then(lens_profile::raw_shot);
        let capture = lens_profile::capture(asset.exif_info.as_ref(), raw.as_ref());
        merged.lens = lens_profile::reproject_lens(merged.lens, Some(&capture));
    }
    let manifest = EditManifest::from_edits(&merged);
    let saved = state
        .edits
        .put(
            job.user_id,
            asset_id,
            EditWrite {
                manifest,
                immich_updated_at: asset.updated_at,
                immich_checksum: asset.checksum,
                action: Some("Paste edits"),
            },
        )
        .await?;
    Ok(serde_json::json!({
        "hash": saved.hash,
        "updated_at": saved.updated_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(extra: serde_json::Value) -> Result<PasteEditsParams, serde_json::Error> {
        let mut value = serde_json::json!({ "manifest": { "schema_version": 1, "ops": {} } });
        if let (Some(target), Some(source)) = (value.as_object_mut(), extra.as_object()) {
            target.extend(source.clone());
        }
        serde_json::from_value(value)
    }

    #[test]
    fn per_tool_params_merge_only_the_checked_tools() {
        let tools = params(serde_json::json!({ "tools": { "hsl": true, "lens": true } }))
            .unwrap()
            .tools;
        assert!(tools.hsl && tools.lens);
        assert!(!tools.curves && !tools.bw && !tools.geometry);
    }

    #[test]
    fn params_without_tools_paste_the_default_tools() {
        assert_eq!(
            params(serde_json::json!({})).unwrap().tools,
            MergeSections::paste_default()
        );
    }

    #[test]
    fn a_job_queued_with_sections_by_a_pre_v0_8_client_is_refused() {
        let err = params(serde_json::json!({ "sections": { "basic": true } })).unwrap_err();
        assert!(
            err.to_string().contains("unknown field `sections`"),
            "{err}"
        );
    }
}
