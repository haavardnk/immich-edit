use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::Notify;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    News,
    Visit,
}

struct Watch<T> {
    caller: T,
    news: bool,
    renewed: bool,
    bell: Arc<Notify>,
}

pub struct Watched<T>(Arc<Mutex<HashMap<Uuid, Watch<T>>>>);

impl<T> Clone for Watched<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Default for Watched<T> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<T: Clone> Watched<T> {
    pub fn start(&self, owner: Uuid, caller: T, reason: Reason) -> Option<Watching<T>> {
        let bell = Arc::new(Notify::new());
        match self.lock().entry(owner) {
            Entry::Occupied(mut running) => {
                let watch = running.get_mut();
                watch.caller = caller;
                watch.renewed = true;
                if reason == Reason::News {
                    watch.news = true;
                    watch.bell.notify_one();
                }
                return None;
            }
            Entry::Vacant(free) => free.insert(Watch {
                caller: caller.clone(),
                news: false,
                renewed: false,
                bell: bell.clone(),
            }),
        };
        Some(Watching {
            owner,
            caller,
            watched: self.clone(),
            bell,
            ended: false,
        })
    }
}

impl<T> Watched<T> {
    fn lock(&self) -> MutexGuard<'_, HashMap<Uuid, Watch<T>>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub struct Watching<T> {
    owner: Uuid,
    caller: T,
    watched: Watched<T>,
    bell: Arc<Notify>,
    ended: bool,
}

impl<T: Clone> Watching<T> {
    pub fn caller(&mut self) -> &T {
        if let Some(watch) = self.watched.lock().get_mut(&self.owner) {
            self.caller = watch.caller.clone();
            watch.news = false;
            watch.renewed = false;
        }
        &self.caller
    }

    pub async fn news_within(&self, wait: Duration) -> bool {
        tokio::time::timeout(wait, self.bell.notified())
            .await
            .is_ok()
    }

    pub fn goes_on(&mut self, signed_out: bool) -> bool {
        let mut watched = self.watched.lock();
        let goes_on = watched
            .get(&self.owner)
            .is_some_and(|watch| watch.news || (signed_out && watch.renewed));
        if !goes_on {
            watched.remove(&self.owner);
            self.ended = true;
        }
        goes_on
    }
}

impl<T> Drop for Watching<T> {
    fn drop(&mut self) {
        if !self.ended {
            self.watched.lock().remove(&self.owner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: Uuid = Uuid::from_u128(1);

    #[tokio::test]
    async fn news_during_the_last_look_starts_another() {
        let watched = Watched::default();
        let mut watching = watched.start(OWNER, 1, Reason::Visit).unwrap();
        assert!(
            watched
                .start(Uuid::from_u128(2), 1, Reason::Visit)
                .is_some()
        );
        assert!(!watching.news_within(Duration::ZERO).await);
        assert!(watched.start(OWNER, 1, Reason::News).is_none());
        assert!(watching.news_within(Duration::ZERO).await);
        assert!(watching.goes_on(false));
        watching.caller();
        assert!(watched.start(OWNER, 1, Reason::Visit).is_none());
        assert!(!watching.goes_on(false));
        assert!(watched.start(OWNER, 1, Reason::Visit).is_some());
    }

    #[test]
    fn a_new_sign_in_replaces_the_old_one() {
        let watched = Watched::default();
        let mut watching = watched.start(OWNER, "old", Reason::News).unwrap();
        assert_eq!(*watching.caller(), "old");
        assert!(watched.start(OWNER, "new", Reason::Visit).is_none());
        assert!(watching.goes_on(true));
        assert_eq!(*watching.caller(), "new");
        assert!(!watching.goes_on(true));
    }

    #[test]
    fn a_watcher_that_stops_early_makes_way() {
        let watched = Watched::default();
        drop(watched.start(OWNER, 1, Reason::News));
        assert!(watched.start(OWNER, 1, Reason::News).is_some());
    }
}
