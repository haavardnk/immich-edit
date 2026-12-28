use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use super::StagingError;
use super::store::{ImportStore, Reserved};
use crate::services::disk_space::{DISK_RESERVE, available_bytes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortage {
    Limit,
    Disk,
}

fn may_start(limit: u64, reserved: Reserved, size: u64, available: u64) -> Result<(), Shortage> {
    let nothing_else = reserved.size == 0;
    if !nothing_else && reserved.size.saturating_add(size) > limit {
        return Err(Shortage::Limit);
    }
    fits_on_disk(reserved.missing.saturating_add(size), available)
}

fn fits_on_disk(bytes: u64, available: u64) -> Result<(), Shortage> {
    if available < bytes.saturating_add(DISK_RESERVE) {
        return Err(Shortage::Disk);
    }
    Ok(())
}

pub(super) struct Room {
    limit: u64,
    starting: AtomicU64,
    writing: Mutex<HashMap<u64, u64>>,
    gate: tokio::sync::Mutex<()>,
}

pub(super) struct Admission<'a> {
    room: &'a Room,
    size: u64,
    disk: u64,
    chunk: u64,
}

impl Drop for Admission<'_> {
    fn drop(&mut self) {
        self.room.starting.fetch_sub(self.size, Ordering::SeqCst);
        if let Some(writing) = self.room.writing().get_mut(&self.disk) {
            *writing -= self.chunk;
        }
    }
}

impl Room {
    pub(super) fn new(limit: u64) -> Self {
        Self {
            limit,
            starting: AtomicU64::new(0),
            writing: Mutex::default(),
            gate: tokio::sync::Mutex::new(()),
        }
    }

    pub(super) async fn start_file(
        &self,
        store: &ImportStore,
        root: &Path,
        size: u64,
        chunk: u64,
    ) -> Result<Admission<'_>, StagingError> {
        let _gate = self.gate.lock().await;
        let starting = self.starting.load(Ordering::SeqCst);
        let mut reserved = store.reserved().await?;
        reserved.size += starting;
        reserved.missing += starting;
        let disk = disk_of(root).await?;
        may_start(self.limit, reserved, size, disk.available).map_err(StagingError::Full)?;
        Ok(self.admission(size, disk.id, chunk))
    }

    pub(super) async fn continue_file(
        &self,
        root: &Path,
        chunk: u64,
    ) -> Result<Admission<'_>, StagingError> {
        let _gate = self.gate.lock().await;
        let disk = disk_of(root).await?;
        let writing = self.writing().get(&disk.id).copied().unwrap_or(0);
        fits_on_disk(writing + chunk, disk.available).map_err(StagingError::Full)?;
        Ok(self.admission(0, disk.id, chunk))
    }

    fn writing(&self) -> MutexGuard<'_, HashMap<u64, u64>> {
        self.writing
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn admission(&self, size: u64, disk: u64, chunk: u64) -> Admission<'_> {
        self.starting.fetch_add(size, Ordering::SeqCst);
        *self.writing().entry(disk).or_default() += chunk;
        Admission {
            room: self,
            size,
            disk,
            chunk,
        }
    }
}

struct Disk {
    id: u64,
    available: u64,
}

async fn disk_of(root: &Path) -> Result<Disk, StagingError> {
    let root = root.to_path_buf();
    let look = move || {
        Ok::<_, std::io::Error>(Disk {
            id: std::fs::metadata(&root)?.dev(),
            available: available_bytes(&root)?,
        })
    };
    Ok(tokio::task::spawn_blocking(look).await??)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024 * 1024 * 1024;

    fn reserved(size: u64, missing: u64) -> Reserved {
        Reserved { size, missing }
    }

    #[test]
    fn a_file_starts_only_when_all_of_it_fits_the_limit() {
        let cases = [
            (reserved(40 * GB, 0), 10 * GB, Ok(())),
            (reserved(40 * GB, 39 * GB), 40 * GB, Err(Shortage::Limit)),
            (reserved(0, 0), 60 * GB, Ok(())),
            (reserved(GB, 0), 60 * GB, Err(Shortage::Limit)),
            (reserved(60 * GB, 59 * GB), 1, Err(Shortage::Limit)),
        ];
        for (held, size, expected) in cases {
            assert_eq!(
                may_start(50 * GB, held, size, 1000 * GB),
                expected,
                "{held:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_large_file_holds_room_only_on_its_own_disk() {
        let folder = tempfile::tempdir().unwrap();
        let room = Room::new(50 * GB);
        let here = disk_of(folder.path()).await.unwrap();
        let _elsewhere = room.admission(0, here.id + 1, here.available);
        assert!(room.continue_file(folder.path(), 1).await.is_ok());
        let _here = room.admission(0, here.id, here.available);
        assert!(room.continue_file(folder.path(), 1).await.is_err());
    }

    #[test]
    fn a_file_starts_only_when_the_disk_holds_every_started_file() {
        let held = reserved(20 * GB, 15 * GB);
        let needed = 15 * GB + 5 * GB + DISK_RESERVE;
        assert_eq!(may_start(50 * GB, held, 5 * GB, needed), Ok(()));
        let short = may_start(50 * GB, held, 5 * GB, needed - 1);
        assert_eq!(short, Err(Shortage::Disk));
    }
}
