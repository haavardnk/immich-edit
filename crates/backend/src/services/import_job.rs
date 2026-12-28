use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub mod arrivals;
mod credits;
mod follow_up;
mod library;
mod send;

use crate::error::AppError;
use crate::immich::{ImmichClient, ImmichError};
use crate::services::export::job_immich;
use crate::services::file_names::{NameContext, Seq};
use crate::services::imports::{FileKind, FileState, IMPORT_NAMES, ImportFile, Shot};
use crate::services::job_runner::{ItemOutcome, JobItemError};
use crate::services::job_store::{
    IMPORT_JOB_KIND, JobItemRecord, JobRecord, JobSignIn, JobStatus, NewJob, NewJobItem,
};
use crate::services::libraries::watching::Reason;
use crate::services::render::RenderIdentity;
use crate::state::AppState;
use library::Written;

#[derive(Debug, Serialize, Deserialize)]
struct ImportJobParams {
    import_id: Uuid,
}

struct Sending<'a> {
    state: &'a AppState,
    immich: &'a ImmichClient,
    identity: RenderIdentity,
    import: Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct SentFile {
    position: i64,
    asset_id: Uuid,
    added: bool,
    #[serde(skip)]
    kind: FileKind,
    #[serde(skip)]
    since: Option<DateTime<Utc>>,
}

pub async fn start(state: &AppState, sign_in: JobSignIn<'_>, import: Uuid) -> Result<(), AppError> {
    let store = state.imports.store();
    let items: Vec<NewJobItem> = store
        .open_shots(import)
        .await?
        .into_iter()
        .map(|shot| NewJobItem {
            asset_id: shot.to_string(),
            idempotency_key: None,
            position: shot,
            variant: 0,
        })
        .collect();
    if items.is_empty() {
        return Ok(());
    }
    let new = NewJob {
        owner: sign_in.owner,
        server_epoch: sign_in.server_epoch,
        auth_session_id: sign_in.session_id,
        kind: IMPORT_JOB_KIND,
        target: &serde_json::Value::Null,
        params: &serde_json::json!(ImportJobParams { import_id: import }),
        items: &items,
        cred: sign_in.cred,
        auth_kind: sign_in.auth_kind,
        pin_edits: false,
        items_wait: true,
    };
    state.jobs.create_import_job(import, new).await?;
    Ok(())
}

pub async fn resume(
    state: &AppState,
    sign_in: JobSignIn<'_>,
    import: Uuid,
    job: Option<Uuid>,
) -> Result<(), AppError> {
    let job = match job {
        Some(id) => state.jobs.get_job(id).await?,
        None => None,
    };
    if job.is_some_and(|job| matches!(job.status, JobStatus::Pending | JobStatus::Running)) {
        return Ok(state.jobs.resume_imports(sign_in).await?);
    }
    start(state, sign_in, import).await
}

pub async fn run_import_item(
    state: &AppState,
    job: &JobRecord,
    item: &JobItemRecord,
) -> ItemOutcome {
    let params: ImportJobParams = serde_json::from_value(job.params.clone())?;
    if state.jobs.job_credential(job.id).await?.is_none() {
        return Err(JobItemError::SignedOut);
    }
    let immich = job_immich(state, job).await?;
    let sending = Sending {
        state,
        immich: &immich,
        identity: RenderIdentity {
            owner: job.user_id,
            server_epoch: job.server_epoch,
        },
        import: params.import_id,
    };
    let _shot = state
        .imports
        .lock_shot(params.import_id, item.position)
        .await;
    let shot = state
        .imports
        .store()
        .shot(job.user_id, params.import_id, item.position)
        .await
        .map_err(AppError::from)?
        .ok_or_else(|| JobItemError::msg("the files were discarded"))?;
    if let Some(destination) = &shot.options.destination {
        let written = sending.write_shot(&shot, destination, item.position).await;
        let store = state.imports.store();
        if store
            .is_last(sending.import)
            .await
            .map_err(AppError::from)?
        {
            arrivals::watch(state, immich.clone(), sending.identity, Reason::News);
        }
        let Written { added, warnings } =
            written.map_err(|error| JobItemError::msg(error.to_string()))?;
        let report = Report {
            warnings,
            ..Report::default()
        };
        return Ok(item_result(&shot, added, &report));
    }
    let report = sending.run(&shot, item.position).await;
    let trouble = !(report.failures.is_empty() && report.warnings.is_empty());
    if trouble && sending.signed_out().await {
        return Err(JobItemError::SignedOut);
    }
    if !report.failures.is_empty() {
        return Err(JobItemError::msg(report.failures.join("; ")));
    }
    if report.unread {
        return Err(JobItemError::Later);
    }
    let added = report.sent.iter().any(|file| file.added);
    Ok(item_result(&shot, added, &report))
}

fn item_result(shot: &Shot, added: bool, report: &Report) -> serde_json::Value {
    serde_json::json!({
        "filename": shot.files.first().map(file_name),
        "status": if added { "created" } else { "duplicate" },
        "files": report.sent,
        "warnings": report.warnings,
    })
}

#[derive(Default)]
struct Report {
    sent: Vec<SentFile>,
    failures: Vec<String>,
    warnings: Vec<String>,
    unread: bool,
}

impl Sending<'_> {
    async fn signed_out(&self) -> bool {
        matches!(self.immich.me().await, Err(ImmichError::Unauthorized))
    }

    async fn run(&self, shot: &Shot, number: i64) -> Report {
        let mut report = Report::default();
        let mut left: Vec<&ImportFile> = Vec::new();
        for file in &shot.files {
            match (file.state, FileKind::of(&file.path)) {
                (FileState::Sent, FileKind::Sidecar) => self.remove_staged(file).await,
                (FileState::Staged, FileKind::Sidecar) => left.push(file),
                _ => {}
            }
        }
        for file in &shot.files {
            let kind = FileKind::of(&file.path);
            if kind == FileKind::Sidecar || file.state == FileState::Skipped {
                continue;
            }
            match self.settle(shot, file, number).await {
                Ok(settled) => {
                    left.retain(|sidecar| Some(sidecar.position) != settled.sidecar);
                    report.sent.push(SentFile {
                        position: file.position,
                        asset_id: settled.asset,
                        added: settled.added,
                        kind,
                        since: file.updated_at.parse().ok(),
                    });
                }
                Err(error) => report
                    .failures
                    .push(format!("{}: {error}", file_name(file))),
            }
        }
        if report.failures.is_empty() {
            report.failures.extend(left.into_iter().map(|sidecar| {
                format!(
                    "{}: Immich takes one sidecar, and only with a new photo. It is kept here.",
                    file_name(sidecar)
                )
            }));
        }
        self.follow_up(shot, number, &mut report).await;
        report
    }
}

fn file_name(file: &ImportFile) -> &str {
    file.path.rsplit('/').next().unwrap_or(&file.path)
}

fn captured(file: &ImportFile) -> Option<NaiveDateTime> {
    file.captured_at.as_deref()?.parse().ok()
}

fn modified(file: &ImportFile) -> Option<NaiveDateTime> {
    let time = DateTime::parse_from_rfc3339(file.modified_at.as_deref()?).ok()?;
    Some(time.naive_utc())
}

fn taken_on(shot: &Shot) -> Option<NaiveDate> {
    let files = &shot.files;
    files
        .iter()
        .find_map(captured)
        .or_else(|| files.iter().find_map(modified))
        .map(|time| time.date())
}

fn new_name(shot: &Shot, file: &ImportFile, number: i64) -> Result<String, AppError> {
    let original = file_name(file);
    if shot.options.filename_template.is_none() {
        return Ok(original.to_string());
    }
    let template = IMPORT_NAMES.parse(shot.options.filename_template.as_deref())?;
    let stem = template.render(&NameContext {
        original,
        date: taken_on(shot),
        seq: Seq {
            position: number as u32,
            total: shot.total as u32,
        },
        preset: None,
    });
    Ok(match original.rsplit_once('.') {
        Some((_, extension)) => format!("{stem}.{extension}"),
        None => stem,
    })
}
