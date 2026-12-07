use raw_pipeline::edit_manifest::EditManifest;
use raw_pipeline::edits::LOOK_AMOUNT_FULL;
use serde::Deserialize;
use uuid::Uuid;

use crate::asset_key::AssetKey;
use crate::services::edits_store::EditWrite;
use crate::services::job_runner::{ItemOutcome, JobItemError};
use crate::services::job_store::JobRecord;
use crate::services::preset_merge::{PresetTarget, merge_preset};
use crate::services::render::RenderIdentity;
use crate::state::AppState;

pub const APPLY_PRESET_KIND: &str = "apply_preset";

#[derive(Debug, Deserialize)]
pub struct ApplyPresetParams {
    pub preset_id: Uuid,
    #[serde(default = "full_amount")]
    pub amount: f64,
}

fn full_amount() -> f64 {
    LOOK_AMOUNT_FULL
}

fn preset_action(name: &str, amount: f64) -> String {
    if amount == LOOK_AMOUNT_FULL {
        format!("Apply preset: {name}")
    } else {
        format!("Apply preset: {name} ({amount}%)")
    }
}

pub async fn run_apply_preset_item(
    state: &AppState,
    job: &JobRecord,
    asset_id: AssetKey,
) -> ItemOutcome {
    let params: ApplyPresetParams = serde_json::from_value(job.params.clone())
        .map_err(|e| JobItemError::msg(format!("invalid apply preset params: {e}")))?;
    let preset = state
        .edits
        .get_preset(job.user_id, params.preset_id)
        .await?
        .ok_or_else(|| JobItemError::msg("preset not found"))?;
    let current = state
        .edits
        .get_edits_or_default(job.user_id, asset_id)
        .await?;
    let immich = crate::services::export::job_immich(state, job).await?;
    let asset = immich.asset(asset_id.source()).await?;
    asset.ensure_developable()?;
    let target = PresetTarget {
        identity: RenderIdentity {
            owner: job.user_id,
            server_epoch: job.server_epoch,
        },
        immich: &immich,
        source: asset_id.source(),
        known: Some(&asset),
    };
    let merged = merge_preset(state, target, current, &preset, params.amount).await?;
    let manifest = EditManifest::from_edits(&merged);
    let action = preset_action(&preset.name, params.amount);
    let saved = state
        .edits
        .put(
            job.user_id,
            asset_id,
            EditWrite {
                manifest,
                immich_updated_at: asset.updated_at,
                immich_checksum: asset.checksum,
                action: Some(&action),
            },
        )
        .await?;
    Ok(serde_json::json!({
        "hash": saved.hash,
        "updated_at": saved.updated_at,
        "preset": preset.name,
        "amount": params.amount,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_defaults_to_full() {
        let parsed: ApplyPresetParams =
            serde_json::from_value(serde_json::json!({ "preset_id": Uuid::nil() })).unwrap();
        assert_eq!(parsed.amount, LOOK_AMOUNT_FULL);
    }

    #[test]
    fn action_names_a_partial_amount() {
        assert_eq!(preset_action("Warm", 100.0), "Apply preset: Warm");
        assert_eq!(preset_action("Warm", 50.0), "Apply preset: Warm (50%)");
    }
}
