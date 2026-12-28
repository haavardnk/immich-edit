use std::io;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use super::{ImportStaging, StagingError};
use crate::safe_path;
use crate::services::libraries::place::make_folder;

pub(super) struct ImportFolder {
    pub(super) id: Uuid,
    pub(super) path: PathBuf,
}

impl ImportStaging {
    pub(super) async fn folders_without_import(
        &self,
        owner: Option<Uuid>,
    ) -> Result<Vec<ImportFolder>, StagingError> {
        let root = self.root().to_path_buf();
        let folders = tokio::task::spawn_blocking(move || list(&root, owner)).await??;
        let live = self.store().ids().await?;
        Ok(folders
            .into_iter()
            .filter(|folder| !live.contains(&folder.id))
            .collect())
    }
}

const LIBRARY_STAGING: &str = ".immich-edit";

impl ImportStaging {
    pub async fn stage_in_library(&self, import: Uuid, root: &Path) -> Result<(), StagingError> {
        let id = import.to_string();
        let folder = safe_path::join(root, &[LIBRARY_STAGING, &id])?;
        let path = folder
            .to_str()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        self.store().set_folder(import, path).await?;
        let root = root.to_path_buf();
        let made = move || make_folder(&root, &[LIBRARY_STAGING.into(), id]);
        tokio::task::spawn_blocking(made).await??;
        Ok(())
    }

    pub async fn clear_libraries(&self) -> Result<(), StagingError> {
        for (import, folder) in self.store().finished_folders().await? {
            self.remove_folder(import, folder.clone()).await?;
            if let Some(shared) = folder.parent() {
                let _ = std::fs::remove_dir(shared);
            }
            self.store().forget_folder(import).await?;
        }
        Ok(())
    }
}

fn list(root: &Path, owner: Option<Uuid>) -> io::Result<Vec<ImportFolder>> {
    let mut folders = Vec::new();
    for owner in uuid_folders(root)?
        .into_iter()
        .filter(|folder| owner.is_none_or(|owner| owner == folder.id))
    {
        folders.extend(uuid_folders(&owner.path)?);
    }
    Ok(folders)
}

fn uuid_folders(dir: &Path) -> io::Result<Vec<ImportFolder>> {
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry
            .file_name()
            .to_str()
            .and_then(|name| Uuid::parse_str(name).ok());
        if let Some(id) = name
            && entry.file_type()?.is_dir()
        {
            folders.push(ImportFolder {
                id,
                path: entry.path(),
            });
        }
    }
    Ok(folders)
}
