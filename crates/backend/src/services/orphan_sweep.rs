use std::collections::HashMap;
use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, Utc};
use futures_util::StreamExt;
use futures_util::stream;
use tokio::sync::watch;
use uuid::Uuid;

use crate::error::AppError;
use crate::immich::dto::{AssetDetail, UploadCheck};
use crate::immich::url::resolve_immich_base;
use crate::immich::{ClientTimeout, ImmichClient, ImmichError, ImmichResult};
use crate::services::auth_store::AuthContext;
use crate::services::edits_store::AssetCheck;
use crate::state::AppState;

const GRACE_DAYS: i64 = 30;
const FANOUT: usize = 4;
const CHECKSUM_BATCH: usize = 500;
const FIRST_RUN: StdDuration = StdDuration::from_secs(5 * 60);
const PERIOD: StdDuration = StdDuration::from_secs(24 * 3600);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Read {
    Present {
        owned: bool,
        checksum: Option<String>,
    },
    Hidden,
    Unknown,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SweepReport {
    pub checked: usize,
    pub marked: usize,
    pub collected: usize,
}

pub fn spawn(state: AppState, mut shutdown: watch::Receiver<bool>) {
    tokio::spawn(async move {
        let start = tokio::time::Instant::now() + FIRST_RUN;
        let mut interval = tokio::time::interval_at(start, PERIOD);
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    let report = sweep(&state, Utc::now()).await;
                    if report != SweepReport::default() {
                        tracing::info!(
                            checked = report.checked,
                            marked = report.marked,
                            collected = report.collected,
                            "swept local data of photos deleted in immich"
                        );
                    }
                }
                _ = shutdown.changed() => break,
            }
        }
    });
}

pub async fn sweep(state: &AppState, now: DateTime<Utc>) -> SweepReport {
    let owners = match prepare(state).await {
        Ok(owners) => owners,
        Err(error) => {
            tracing::warn!(%error, "orphan sweep could not list owners");
            return SweepReport::default();
        }
    };
    let mut report = SweepReport::default();
    for owner in owners {
        match sweep_owner(state, owner, now).await {
            Ok(owned) => {
                report.checked += owned.checked;
                report.marked += owned.marked;
                report.collected += owned.collected;
            }
            Err(error) => tracing::warn!(%owner, %error, "orphan sweep failed for an owner"),
        }
    }
    report
}

async fn prepare(state: &AppState) -> Result<Vec<Uuid>, AppError> {
    state.edits.prune_asset_checks().await?;
    Ok(state.edits.edited_owners().await?)
}

async fn sweep_owner(
    state: &AppState,
    owner: Uuid,
    now: DateTime<Utc>,
) -> Result<SweepReport, AppError> {
    let mut report = SweepReport::default();
    let Some(ctx) = state.auth.owner_credential(owner).await? else {
        return Ok(report);
    };
    let Some(client) = owner_client(state, &ctx).await? else {
        return Ok(report);
    };
    if !client.me().await.is_ok_and(|me| me.id == owner) {
        return Ok(report);
    }
    let reads: Vec<(Uuid, Read)> = stream::iter(state.edits.edited_sources(owner).await?)
        .map(|source| {
            let client = &client;
            async move { (source, read(client.asset(source).await, owner)) }
        })
        .buffer_unordered(FANOUT)
        .collect()
        .await;
    report.checked = reads.len();
    let mut checks = Vec::with_capacity(reads.len());
    let mut hidden = Vec::new();
    let mut trusted = true;
    for (source, read) in reads {
        match read {
            Read::Present { owned, checksum } => {
                checks.push((source, AssetCheck::Present { owned, checksum }))
            }
            Read::Hidden => hidden.push(source),
            Read::Unknown => trusted = false,
        }
    }
    if trusted {
        let owned = state.edits.owned_checksums(owner).await?;
        match confirm_gone(&client, &owned, &hidden).await {
            Some(confirmed) => checks.extend(confirmed),
            None => trusted = false,
        }
    }
    report.marked = state.edits.record_checks(owner, &checks, now).await?;
    if !trusted {
        return Ok(report);
    }
    for source in state
        .edits
        .expired_orphans(owner, now - Duration::days(GRACE_DAYS))
        .await?
    {
        for key in state.edits.delete_source(owner, source).await? {
            state
                .edited_thumb
                .purge_asset(ctx.server_epoch, owner, key)
                .await;
        }
        report.collected += 1;
    }
    Ok(report)
}

async fn confirm_gone(
    client: &ImmichClient,
    owned: &HashMap<Uuid, String>,
    hidden: &[Uuid],
) -> Option<Vec<(Uuid, AssetCheck)>> {
    let candidates: Vec<(Uuid, &String)> = hidden
        .iter()
        .filter_map(|source| owned.get(source).map(|checksum| (*source, checksum)))
        .collect();
    let mut confirmed = Vec::with_capacity(candidates.len());
    for batch in candidates.chunks(CHECKSUM_BATCH) {
        let mut seen = std::collections::HashSet::with_capacity(batch.len());
        let checksums: Vec<String> = batch
            .iter()
            .filter(|(_, checksum)| seen.insert(checksum.as_str()))
            .map(|(_, checksum)| (*checksum).clone())
            .collect();
        let answers: HashMap<String, UploadCheck> = client
            .upload_check(&checksums)
            .await
            .ok()?
            .into_iter()
            .map(|answer| (answer.id.clone(), answer))
            .collect();
        for (source, checksum) in batch {
            confirmed.push((*source, gone_check(answers.get(*checksum), *source)?));
        }
    }
    Some(confirmed)
}

fn gone_check(answer: Option<&UploadCheck>, source: Uuid) -> Option<AssetCheck> {
    let answer = answer?;
    match answer.action.as_str() {
        "accept" => Some(AssetCheck::Missing),
        "reject" if answer.asset_id == Some(source) => Some(AssetCheck::Present {
            owned: true,
            checksum: None,
        }),
        "reject" if answer.asset_id.is_some() => Some(AssetCheck::Missing),
        _ => None,
    }
}

async fn owner_client(
    state: &AppState,
    ctx: &AuthContext,
) -> Result<Option<ImmichClient>, AppError> {
    let Some(cred) = ctx.immich_cred.to_utf8() else {
        return Ok(None);
    };
    let base = resolve_immich_base(&state.instance).await?;
    let client = ImmichClient::with_auth(
        base,
        ctx.auth_kind.immich_auth(cred),
        ClientTimeout::Total(StdDuration::from_secs(state.config.request_timeout_secs)),
        state.config.cf_access.as_ref(),
    )
    .map_err(|e| AppError::internal("build immich client", &e))?;
    Ok(Some(client))
}

fn read(result: ImmichResult<AssetDetail>, owner: Uuid) -> Read {
    match result {
        Ok(asset) => Read::Present {
            owned: asset.owned_by(owner),
            checksum: asset.checksum,
        },
        Err(ImmichError::NotFound) => Read::Hidden,
        Err(ImmichError::Rejected {
            status: 400,
            message,
        }) if message.starts_with("Not found or no ") => Read::Hidden,
        Err(_) => Read::Unknown,
    }
}
