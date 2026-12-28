use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use futures_util::stream;
use uuid::Uuid;

use super::library::is_sidecar;
use super::{Report, Sending, SentFile};
use crate::error::AppError;
use crate::immich::{ImmichClient, ImmichError};
use crate::services::imports::{FileKind, FileState, ImportFile, Shot, WaitingFile};
use crate::services::libraries::watching::{Reason, Watching};
use crate::services::render::RenderIdentity;
use crate::state::AppState;

const FIRST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(20 * 60);
const SHOTS_AT_ONCE: usize = 4;

struct Arrival {
    asset: Uuid,
    since: Option<DateTime<Utc>>,
    live: bool,
}

type Found = HashMap<String, Arrival>;

pub fn watch(state: &AppState, immich: ImmichClient, identity: RenderIdentity, reason: Reason) {
    let watched = state.libraries.watched();
    let Some(mut watching) = watched.start(identity.owner, (immich, identity), reason) else {
        return;
    };
    let state = state.clone();
    tokio::spawn(async move {
        loop {
            let signed_out = follow(&state, &mut watching).await;
            if !watching.goes_on(signed_out) {
                return;
            }
        }
    });
}

async fn follow(state: &AppState, watching: &mut Watching<(ImmichClient, RenderIdentity)>) -> bool {
    let mut since = Instant::now();
    let mut wait = FIRST_WAIT;
    while since.elapsed() < PATIENCE {
        let (immich, identity) = watching.caller();
        match pass(state, immich, *identity).await {
            Ok(Pass { left: 0, .. }) => return false,
            Err(AppError::UpstreamAuth) => return true,
            Ok(Pass { arrived: 0, .. }) => {}
            Ok(_) => (since, wait) = (Instant::now(), FIRST_WAIT),
            Err(error) => tracing::warn!(%error, "follow imported library files"),
        }
        if watching.news_within(wait).await {
            tokio::time::sleep(FIRST_WAIT).await;
            (since, wait) = (Instant::now(), FIRST_WAIT);
        } else {
            wait = (wait * 2).min(LONGEST_WAIT);
        }
    }
    false
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Pass {
    pub arrived: usize,
    pub left: usize,
}

pub async fn pass(
    state: &AppState,
    immich: &ImmichClient,
    identity: RenderIdentity,
) -> Result<Pass, AppError> {
    let store = state.imports.store();
    let mut busy = 0;
    for import in store.unscanned(identity.owner).await? {
        if import.busy {
            busy += 1;
            continue;
        }
        request_scan(state, immich, identity.owner, import.id).await?;
        store.mark_scanned(import.id, import.written).await?;
    }
    state.imports.clear_libraries().await?;
    let mut shots: BTreeMap<(Uuid, i64), Vec<WaitingFile>> = BTreeMap::new();
    for file in store.waiting(identity.owner).await? {
        shots
            .entry((file.import, file.shot))
            .or_default()
            .push(file);
    }
    let found = arrived(immich, shots.values().flatten()).await?;
    let left = shots.len();
    let ready = shots
        .into_iter()
        .filter(|(_, files)| is_complete(files.iter().map(|file| file.target.as_str()), &found))
        .map(|((import, number), _)| import_shot(state, immich, identity, import, number, &found));
    let arrived = stream::iter(ready)
        .buffer_unordered(SHOTS_AT_ONCE)
        .filter_map(async |done| match done {
            Ok(done) => done.then_some(()),
            Err(error) => {
                tracing::warn!(%error, "finish an imported library photo");
                None
            }
        })
        .count()
        .await;
    Ok(Pass {
        arrived,
        left: left - arrived + busy,
    })
}

async fn request_scan(
    state: &AppState,
    immich: &ImmichClient,
    owner: Uuid,
    import: Uuid,
) -> Result<(), AppError> {
    let Some(library) = state.imports.store().library(owner, import).await? else {
        return Ok(());
    };
    match immich.scan_library(library).await {
        Ok(()) => Ok(()),
        Err(ImmichError::Unauthorized) if immich.me().await.is_err() => Err(AppError::UpstreamAuth),
        Err(ImmichError::Unauthorized | ImmichError::Rejected { .. } | ImmichError::NotFound) => {
            tracing::info!(%library, "immich finds imported files at its next scan");
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

async fn arrived(
    immich: &ImmichClient,
    files: impl Iterator<Item = &WaitingFile>,
) -> Result<Found, AppError> {
    let mut folders: Vec<&str> = files
        .filter_map(|file| Some(file.target.rsplit_once('/')?.0))
        .collect();
    folders.sort_unstable();
    folders.dedup();
    let mut found = Found::new();
    for folder in folders {
        for asset in immich.folder_assets(folder).await? {
            if let Some(path) = asset.original_path {
                let arrival = Arrival {
                    asset: asset.id.source(),
                    since: asset.created_at.and_then(|at| at.parse().ok()),
                    live: asset.live_photo_video_id.is_some(),
                };
                found.insert(path, arrival);
            }
        }
    }
    Ok(found)
}

fn is_complete<'a>(targets: impl Iterator<Item = &'a str>, found: &Found) -> bool {
    let files: Vec<_> = targets
        .map(|target| (FileKind::of(target), found.get(target)))
        .collect();
    let live = files
        .iter()
        .any(|(_, arrival)| arrival.is_some_and(|arrival| arrival.live));
    files
        .iter()
        .all(|(kind, arrival)| arrival.is_some() || (live && *kind == FileKind::Video))
}

async fn import_shot(
    state: &AppState,
    immich: &ImmichClient,
    identity: RenderIdentity,
    import: Uuid,
    number: i64,
    found: &Found,
) -> Result<bool, AppError> {
    let store = state.imports.store();
    let _shot = state.imports.lock_shot(import, number).await;
    let Some(shot) = store.shot(identity.owner, import, number).await? else {
        return Ok(true);
    };
    let photos = shot.files.iter().filter(|file| !is_sidecar(file));
    let targets = photos
        .filter(|file| file.state != FileState::Skipped)
        .map(|file| match file.state {
            FileState::Sent => file.target.as_deref().unwrap_or_default(),
            _ => "",
        });
    let unwritten = |file: &ImportFile| file.state == FileState::Staged;
    if shot.files.iter().any(unwritten) || !is_complete(targets, found) {
        return Ok(false);
    }
    let sending = Sending {
        state,
        immich,
        identity,
        import,
    };
    let mut report = Report {
        sent: sent_files(&shot, found),
        ..Report::default()
    };
    sending.follow_up(&shot, number, &mut report).await;
    if report.unread {
        return Ok(false);
    }
    let Some(main) = report.sent.first().map(|file| file.asset_id) else {
        return Ok(false);
    };
    if !report.warnings.is_empty() {
        if sending.signed_out().await {
            return Err(AppError::UpstreamAuth);
        }
        store.add_warnings(import, number, &report.warnings).await?;
    }
    for file in shot.files.iter().filter(|file| file.target.is_some()) {
        let asset = file.target.as_ref().and_then(|target| found.get(target));
        store
            .record_arrived(
                import,
                file.position,
                asset.map_or(main, |arrival| arrival.asset),
            )
            .await?;
    }
    Ok(true)
}

fn sent_files(shot: &Shot, found: &Found) -> Vec<SentFile> {
    shot.files
        .iter()
        .filter_map(|file| {
            let arrival = found.get(file.target.as_ref()?)?;
            Some(SentFile {
                position: file.position,
                asset_id: arrival.asset,
                added: file.added,
                kind: FileKind::of(&file.path),
                since: arrival.since,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_video_of_a_live_photo_is_not_waited_for() {
        let complete = |live, targets: &[&str]| {
            let photo = Arrival {
                asset: Uuid::nil(),
                since: None,
                live,
            };
            is_complete(
                targets.iter().copied(),
                &Found::from([("/a/1.HEIC".to_string(), photo)]),
            )
        };
        assert!(complete(true, &["/a/1.HEIC", "/a/1.MOV"]));
        assert!(!complete(false, &["/a/1.HEIC", "/a/1.MOV"]));
        assert!(!complete(true, &["/a/1.HEIC", "/a/1.CR3"]));
        assert!(!complete(true, &["/a/2.MOV"]));
    }
}
