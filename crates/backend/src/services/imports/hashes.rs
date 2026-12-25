use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use sha1::Sha1;
use uuid::Uuid;

type Key = (Uuid, i64);

#[derive(Default)]
pub(super) struct RunningHashes {
    open: Mutex<HashMap<Key, (u64, Sha1)>>,
}

impl RunningHashes {
    fn table(&self) -> MutexGuard<'_, HashMap<Key, (u64, Sha1)>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn take(&self, import: Uuid, position: i64, offset: u64) -> Option<Sha1> {
        let (hashed, hasher) = self.table().remove(&(import, position))?;
        (hashed == offset).then_some(hasher)
    }

    pub(super) fn keep(&self, import: Uuid, position: i64, hashed: u64, hasher: Sha1) {
        self.table().insert((import, position), (hashed, hasher));
    }

    pub(super) fn forget(&self, import: Uuid, position: i64) {
        self.table().remove(&(import, position));
    }

    pub(super) fn forget_import(&self, import: Uuid) {
        self.table().retain(|(id, _), _| *id != import);
    }
}
