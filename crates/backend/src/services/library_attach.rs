use std::collections::BTreeSet;

use uuid::Uuid;

use crate::immich::dto::BulkIdResponse;
use crate::immich::{ImmichClient, ImmichResult};
use crate::services::render::RenderIdentity;
use crate::state::AppState;

pub async fn attach_to_library(
    state: &AppState,
    identity: RenderIdentity,
    immich: &ImmichClient,
    assets: &[Uuid],
    albums: &[Uuid],
    tags: &[Uuid],
) -> Vec<String> {
    let mut warnings = Vec::new();
    for album in albums {
        let added = immich.add_assets_to_album(*album, assets).await;
        warnings.extend(failures(&format!("Album {album}"), added));
    }
    for tag in tags {
        let tagged = immich.set_assets_tag(*tag, assets, true).await;
        if tagged.is_ok() {
            state
                .tag_counts
                .invalidate(identity.owner, identity.server_epoch, *tag)
                .await;
        }
        warnings.extend(failures(&format!("Tag {tag}"), tagged));
    }
    warnings
}

fn failures(target: &str, result: ImmichResult<Vec<BulkIdResponse>>) -> Vec<String> {
    let reasons: BTreeSet<String> = match result {
        Ok(items) => items
            .into_iter()
            .filter(|item| !item.success)
            .map(|item| item.error.unwrap_or_else(|| "unknown".into()))
            .filter(|error| error != "duplicate")
            .collect(),
        Err(error) => BTreeSet::from([error.short()]),
    };
    reasons
        .iter()
        .map(|reason| format!("{target} failed: {reason}"))
        .collect()
}
