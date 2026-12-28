use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::Mutex;

use super::StagingError;
use super::store::{ImportStore, Reserved};
use crate::services::disk_space::available_bytes;

const DISK_RESERVE: u64 = 2 * 1024 * 1024 * 1024;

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
    writing: AtomicU64,
    gate: Mutex<()>,
}

pub(super) struct Admission<'a> {
    room: &'a Room,
    size: u64,
    chunk: u64,
}

impl Drop for Admission<'_> {
    fn drop(&mut self) {
        self.room.starting.fetch_sub(self.size, Ordering::SeqCst);
        self.room.writing.fetch_sub(self.chunk, Ordering::SeqCst);
    }
}

impl Room {
    pub(super) fn new(limit: u64) -> Self {
        Self {
            limit,
            starting: AtomicU64::new(0),
            writing: AtomicU64::new(0),
            gate: Mutex::new(()),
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
        may_start(self.limit, reserved, size, free_space(root).await?)
            .map_err(StagingError::Full)?;
        Ok(self.admission(size, chunk))
    }

    pub(super) async fn continue_file(
        &self,
        root: &Path,
        chunk: u64,
    ) -> Result<Admission<'_>, StagingError> {
        let _gate = self.gate.lock().await;
        let writing = self.writing.load(Ordering::SeqCst);
        fits_on_disk(writing + chunk, free_space(root).await?).map_err(StagingError::Full)?;
        Ok(self.admission(0, chunk))
    }

    fn admission(&self, size: u64, chunk: u64) -> Admission<'_> {
        self.starting.fetch_add(size, Ordering::SeqCst);
        self.writing.fetch_add(chunk, Ordering::SeqCst);
        Admission {
            room: self,
            size,
            chunk,
        }
    }
}

async fn free_space(root: &Path) -> Result<u64, StagingError> {
    let root = root.to_path_buf();
    Ok(tokio::task::spawn_blocking(move || available_bytes(&root)).await??)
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

    #[test]
    fn a_file_starts_only_when_the_disk_holds_every_started_file() {
        let held = reserved(20 * GB, 15 * GB);
        let needed = 15 * GB + 5 * GB + DISK_RESERVE;
        assert_eq!(may_start(50 * GB, held, 5 * GB, needed), Ok(()));
        let short = may_start(50 * GB, held, 5 * GB, needed - 1);
        assert_eq!(short, Err(Shortage::Disk));
    }
}
