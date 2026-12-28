use std::path::PathBuf;
use std::time::Duration;

use chrono::Utc;
use uuid::Uuid;

use super::{Sending, captured, modified, new_name};
use crate::error::AppError;
use crate::immich::{ImmichError, UploadRequest};
use crate::services::cleanup::warn_unless_missing;
use crate::services::imports::{
    FileKind, FileState, ImportFile, ImportStoreError, Shot, StagingError, sidecar_target,
};
use crate::services::trash;

#[derive(Debug, thiserror::Error)]
pub(super) enum SendError {
    #[error("it is in the Immich trash. Restore it there, then try again.")]
    Trashed,
    #[error("Immich did not confirm the upload. The file is kept.")]
    Unconfirmed,
    #[error("the files were discarded")]
    Discarded,
    #[error("the file has no checksum")]
    NoChecksum,
    #[error("{}", .0.short())]
    Immich(#[from] ImmichError),
    #[error(transparent)]
    App(#[from] AppError),
    #[error(transparent)]
    Store(#[from] ImportStoreError),
    #[error("read the staged file: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Staging(#[from] StagingError),
    #[error("write to the library: {0}")]
    Library(std::io::Error),
    #[error("The library's disk is full. The file is kept.")]
    LibraryFull,
    #[error("Another sidecar is already beside the photo. Yours is kept.")]
    SidecarTaken,
    #[error("Another file took its name. Try again.")]
    NameTaken,
}

pub(super) struct Settled {
    pub(super) asset: Uuid,
    pub(super) added: bool,
    pub(super) sidecar: Option<i64>,
}

impl Sending<'_> {
    pub(super) async fn settle(
        &self,
        shot: &Shot,
        file: &ImportFile,
        number: i64,
    ) -> Result<Settled, SendError> {
        let recorded = file.asset_id.as_deref().and_then(|id| id.parse().ok());
        if let (FileState::Sent, Some(asset)) = (file.state, recorded) {
            self.remove_staged(file).await;
            return Ok(Settled {
                asset,
                added: file.added,
                sidecar: None,
            });
        }
        let sidecar = sidecar_of(shot, file);
        let (asset, added) = match self.existing(file).await? {
            Some(asset) => (asset, file.added),
            None => self.upload(shot, file, number, sidecar).await?,
        };
        let sidecar = sidecar.filter(|_| added);
        for done in sidecar.into_iter().chain([file]) {
            self.state
                .imports
                .store()
                .record_sent(self.import, done.position, asset, added)
                .await?;
            self.remove_staged(done).await;
        }
        Ok(Settled {
            asset,
            added,
            sidecar: sidecar.map(|sidecar| sidecar.position),
        })
    }

    async fn existing(&self, file: &ImportFile) -> Result<Option<Uuid>, SendError> {
        let Some((asset, trashed)) = self.lookup(file).await? else {
            return Ok(None);
        };
        if trashed {
            if !file.restore {
                return Err(SendError::Trashed);
            }
            trash::restore(self.state, self.identity, self.immich, &[asset]).await?;
        }
        Ok(Some(asset))
    }

    async fn lookup(&self, file: &ImportFile) -> Result<Option<(Uuid, bool)>, SendError> {
        let sha1 = file.sha1.clone().ok_or(SendError::NoChecksum)?;
        let found = self.immich.upload_check(&[sha1]).await?;
        Ok(found
            .into_iter()
            .find_map(|check| Some((check.asset_id?, check.is_trashed.unwrap_or(false)))))
    }

    async fn upload(
        &self,
        shot: &Shot,
        file: &ImportFile,
        number: i64,
        sidecar: Option<&ImportFile>,
    ) -> Result<(Uuid, bool), SendError> {
        let sidecar = match sidecar {
            Some(sidecar) => Some(tokio::fs::read(self.staged_path(sidecar).await?).await?),
            None => None,
        };
        let content = tokio::fs::File::open(self.staged_path(file).await?).await?;
        let filename = new_name(shot, file, number)?;
        let created = captured(file)
            .or_else(|| modified(file))
            .map_or_else(Utc::now, |time| time.and_utc());
        let changed = modified(file).map_or(created, |time| time.and_utc());
        let store = self.state.imports.store();
        if !store
            .mark_uploading(self.import, file.position, true)
            .await?
        {
            return Err(SendError::Discarded);
        }
        let uploaded = self
            .immich
            .upload_asset(UploadRequest {
                filename: &filename,
                content_type: "application/octet-stream",
                content,
                size: file.size as u64,
                sidecar,
                is_favorite: false,
                created_at: &created.to_rfc3339(),
                modified_at: &changed.to_rfc3339(),
                stall: Duration::from_secs(self.state.config.original_timeout_secs),
            })
            .await;
        if uploaded.as_ref().is_err_and(refused) {
            store
                .mark_uploading(self.import, file.position, false)
                .await?;
        }
        let uploaded = uploaded?;
        match self.lookup(file).await? {
            Some((asset, _)) if asset == uploaded.id => {
                Ok((asset, !uploaded.status.eq_ignore_ascii_case("duplicate")))
            }
            _ => Err(SendError::Unconfirmed),
        }
    }

    pub(super) async fn remove_staged(&self, file: &ImportFile) {
        if let Ok(path) = self.staged_path(file).await {
            warn_unless_missing(tokio::fs::remove_file(&path).await, &path);
        }
    }

    pub(super) async fn staged_path(&self, file: &ImportFile) -> Result<PathBuf, StagingError> {
        let staging = &self.state.imports;
        let dir = staging.dir(self.identity.owner, self.import).await?;
        Ok(dir.file(file.position)?)
    }
}

fn refused(error: &ImmichError) -> bool {
    matches!(
        error,
        ImmichError::Rejected { .. }
            | ImmichError::Unauthorized
            | ImmichError::NotFound
            | ImmichError::Redirect(_)
    )
}

fn sidecar_of<'a>(shot: &'a Shot, photo: &ImportFile) -> Option<&'a ImportFile> {
    let is_sidecar = |file: &&ImportFile| FileKind::of(&file.path) == FileKind::Sidecar;
    let photos: Vec<&str> = shot
        .files
        .iter()
        .filter(|file| !is_sidecar(file) && file.state != FileState::Skipped)
        .map(|file| file.path.as_str())
        .collect();
    shot.files
        .iter()
        .filter(|file| file.state == FileState::Staged && is_sidecar(file))
        .filter(|file| sidecar_target(&file.path, &photos) == Some(photo.path.as_str()))
        .max_by_key(|file| file.path.len())
}
