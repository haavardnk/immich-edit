use std::io;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use super::{ImportStaging, StagingError};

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
