use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bytes::Bytes;
use chrono::Utc;
use sha1::{Digest, Sha1};
use uuid::Uuid;

use super::hashes::RunningHashes;
use super::room::{Room, Shortage};
use super::store::{FileState, ImportRecord, ImportStore, ImportStoreError, Progress};
use crate::safe_path;
use crate::services::cleanup::warn_unless_missing;
use crate::services::keyed_lock::KeyedLocks;

const REHASH_BUFFER: usize = 1024 * 1024;
const NEW_FOLDERS: usize = 3;

#[derive(Debug, thiserror::Error)]
pub enum StagingError {
    #[error("import file not found")]
    NotFound,
    #[error("the import is finished")]
    Finished,
    #[error("the file has {0} bytes")]
    Offset(u64),
    #[error("the chunk does not match its SHA-1")]
    Mismatch,
    #[error("the chunk is empty or runs past the end of the file")]
    ChunkLength,
    #[error("no room to stage: {0:?}")]
    Full(Shortage),
    #[error(transparent)]
    Store(#[from] ImportStoreError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Join(#[from] tokio::task::JoinError),
}

pub struct Chunk {
    pub offset: u64,
    pub sha1: [u8; 20],
    pub bytes: Bytes,
}

struct Inner {
    root: PathBuf,
    store: ImportStore,
    room: Room,
    hashes: RunningHashes,
    locks: KeyedLocks<(Uuid, i64)>,
    shots: KeyedLocks<(Uuid, i64)>,
}

pub struct ImportDir {
    pub path: PathBuf,
    pub in_library: bool,
}

impl ImportDir {
    pub fn file(&self, position: i64) -> io::Result<PathBuf> {
        let extension = if self.in_library { ".part" } else { "" };
        safe_path::join(&self.path, &[&format!("{position}{extension}")])
    }
}

#[derive(Clone)]
pub struct ImportStaging {
    inner: Arc<Inner>,
}

impl ImportStaging {
    pub fn new(data_dir: &Path, limit: u64, store: ImportStore) -> io::Result<Self> {
        let root = data_dir.join("imports");
        std::fs::create_dir_all(&root)?;
        File::open(data_dir)?.sync_all()?;
        Ok(Self {
            inner: Arc::new(Inner {
                root,
                store,
                room: Room::new(limit),
                hashes: RunningHashes::default(),
                locks: KeyedLocks::default(),
                shots: KeyedLocks::default(),
            }),
        })
    }

    pub fn store(&self) -> &ImportStore {
        &self.inner.store
    }

    pub(super) fn root(&self) -> &Path {
        &self.inner.root
    }

    pub(super) fn hashes(&self) -> &RunningHashes {
        &self.inner.hashes
    }

    pub(super) async fn lock_file(
        &self,
        import: Uuid,
        position: i64,
    ) -> crate::services::keyed_lock::KeyedGuard<(Uuid, i64)> {
        self.inner.locks.lock((import, position)).await
    }

    pub async fn lock_shot(
        &self,
        import: Uuid,
        shot: i64,
    ) -> crate::services::keyed_lock::KeyedGuard<(Uuid, i64)> {
        self.inner.shots.lock((import, shot)).await
    }

    pub async fn dir(&self, owner: Uuid, import: Uuid) -> Result<ImportDir, StagingError> {
        let library = self.inner.store.folder(import).await?;
        let in_library = library.is_some();
        let path = match library {
            Some(path) => path,
            None => self.import_dir(owner, import)?,
        };
        Ok(ImportDir { path, in_library })
    }

    pub(super) fn import_dir(&self, owner: Uuid, import: Uuid) -> io::Result<PathBuf> {
        safe_path::join(&self.inner.root, &[&owner.to_string(), &import.to_string()])
    }

    pub async fn append(
        &self,
        owner: Uuid,
        import: Uuid,
        position: i64,
        chunk: Chunk,
    ) -> Result<u64, StagingError> {
        let staging = self.clone();
        tokio::spawn(async move { staging.write_chunk(owner, import, position, chunk).await })
            .await?
    }

    async fn write_chunk(
        &self,
        owner: Uuid,
        import: Uuid,
        position: i64,
        chunk: Chunk,
    ) -> Result<u64, StagingError> {
        let _file_lock = self.lock_file(import, position).await;
        let store = &self.inner.store;
        let slot = store
            .file(owner, import, position)
            .await?
            .ok_or(StagingError::NotFound)?;
        if slot.finished {
            return Err(StagingError::Finished);
        }
        let received = slot.file.received.max(0) as u64;
        if slot.file.state != FileState::Receiving || chunk.offset != received {
            return Err(StagingError::Offset(received));
        }
        let size = slot.file.size.max(0) as u64;
        let len = chunk.bytes.len() as u64;
        let end = received + len;
        if len == 0 || end > size {
            return Err(StagingError::ChunkLength);
        }
        let sent = chunk.bytes.clone();
        let digest = tokio::task::spawn_blocking(move || Sha1::digest(&sent)).await?;
        if digest[..] != chunk.sha1 {
            return Err(StagingError::Mismatch);
        }
        let room = &self.inner.room;
        let root = self.root();
        let dir = self.dir(owner, import).await?;
        let _admission = if dir.in_library {
            room.continue_file(&dir.path, size - received).await?
        } else if received == 0 {
            room.start_file(store, root, size, len).await?
        } else {
            room.continue_file(root, len).await?
        };
        let path = dir.file(position)?;
        let make_folder = !dir.in_library;
        let running = self.inner.hashes.take(import, position, received);
        let target = path.clone();
        let written = tokio::task::spawn_blocking(move || {
            if make_folder && let Some(folder) = target.parent() {
                std::fs::create_dir_all(folder)?;
            }
            write_at(&target, received, &chunk.bytes, running)
        })
        .await?;
        let hasher = match written {
            Ok(hasher) => hasher,
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
                store.restart(import, position, Utc::now()).await?;
                return Err(StagingError::Offset(0));
            }
            Err(error) => return Err(error.into()),
        };
        let complete = end == size;
        let sha1 = complete.then(|| hex::encode(hasher.clone().finalize()));
        let progress = Progress {
            received: end as i64,
            state: if complete {
                FileState::Staged
            } else {
                FileState::Receiving
            },
            sha1: sha1.as_deref(),
        };
        if !store.record_progress(import, position, progress).await? {
            warn_unless_missing(std::fs::remove_file(&path), &path);
            return Err(match store.file(owner, import, position).await? {
                Some(_) => StagingError::Finished,
                None => StagingError::NotFound,
            });
        }
        if !complete {
            self.inner.hashes.keep(import, position, end, hasher);
        }
        Ok(end)
    }

    pub async fn finish(
        &self,
        owner: Uuid,
        import: Uuid,
    ) -> Result<Option<ImportRecord>, StagingError> {
        let staging = self.clone();
        tokio::spawn(async move { staging.skip_missing(owner, import).await }).await?
    }

    async fn skip_missing(
        &self,
        owner: Uuid,
        import: Uuid,
    ) -> Result<Option<ImportRecord>, StagingError> {
        let Some(skipped) = self.inner.store.finish(owner, import).await? else {
            return Ok(None);
        };
        self.inner.hashes.forget_import(import);
        let dir = self.dir(owner, import).await?;
        tokio::task::spawn_blocking(move || {
            for path in skipped.into_iter().flat_map(|position| dir.file(position)) {
                warn_unless_missing(std::fs::remove_file(&path), &path);
            }
        })
        .await?;
        Ok(self.inner.store.get(owner, import).await?)
    }

    pub async fn discard(&self, owner: Uuid, import: Uuid) -> Result<bool, StagingError> {
        let staging = self.clone();
        tokio::spawn(async move {
            let found = staging.inner.store.delete_unsent(owner, import).await?;
            if found {
                let dir = staging.import_dir(owner, import)?;
                staging.remove_folder(import, dir).await?;
                staging.clear_libraries().await?;
            }
            Ok(found)
        })
        .await?
    }

    pub async fn remove_purged(&self, owner: Option<Uuid>) -> Result<(), StagingError> {
        for folder in self.folders_without_import(owner).await? {
            self.remove_folder(folder.id, folder.path).await?;
        }
        self.clear_libraries().await
    }

    pub(super) async fn remove_folder(
        &self,
        import: Uuid,
        dir: PathBuf,
    ) -> Result<(), StagingError> {
        self.inner.hashes.forget_import(import);
        tokio::task::spawn_blocking(move || {
            warn_unless_missing(std::fs::remove_dir_all(&dir), &dir);
        })
        .await?;
        Ok(())
    }
}

fn write_at(path: &Path, offset: u64, bytes: &[u8], running: Option<Sha1>) -> io::Result<Sha1> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    if file.metadata()?.len() < offset {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }
    file.set_len(offset)?;
    let mut hasher = match running {
        Some(hasher) => hasher,
        None => rehash(&mut file, offset)?,
    };
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(bytes)?;
    file.sync_data()?;
    if offset == 0 {
        for dir in path.ancestors().skip(1).take(NEW_FOLDERS) {
            File::open(dir)?.sync_all()?;
        }
    }
    hasher.update(bytes);
    Ok(hasher)
}

fn rehash(file: &mut File, len: u64) -> io::Result<Sha1> {
    let mut hasher = Sha1::new();
    let mut buffer = vec![0; REHASH_BUFFER];
    file.seek(SeekFrom::Start(0))?;
    let mut left = len;
    while left > 0 {
        let want = buffer
            .len()
            .min(usize::try_from(left).unwrap_or(usize::MAX));
        let read = file.read(&mut buffer[..want])?;
        if read == 0 {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
        }
        hasher.update(&buffer[..read]);
        left -= read as u64;
    }
    Ok(hasher)
}

#[cfg(test)]
mod tests;
