use std::collections::VecDeque;

pub(crate) struct RecentCache<K, V> {
    capacity: usize,
    entries: VecDeque<(K, V)>,
}

impl<K: PartialEq, V: Clone> RecentCache<K, V> {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: VecDeque::new(),
        }
    }

    pub(crate) fn get(&mut self, key: &K) -> Option<V> {
        let index = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(index)?;
        let value = entry.1.clone();
        self.entries.push_back(entry);
        Some(value)
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        if let Some(index) = self.entries.iter().position(|(k, _)| *k == key) {
            self.entries.remove(index);
        }
        if self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back((key, value));
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_keeps_an_entry_from_being_evicted_first() {
        let mut cache = RecentCache::new(3);
        cache.insert("frame", 0);
        cache.insert("crop 1", 1);
        cache.insert("crop 2", 2);
        assert_eq!(cache.get(&"frame"), Some(0));
        cache.insert("crop 3", 3);
        assert_eq!(cache.get(&"crop 1"), None);
        assert_eq!(cache.get(&"frame"), Some(0));
        assert_eq!(cache.get(&"crop 2"), Some(2));
        assert_eq!(cache.get(&"crop 3"), Some(3));
    }

    #[test]
    fn inserting_a_present_key_replaces_it_and_clear_empties() {
        let mut cache = RecentCache::new(2);
        cache.insert("frame", 0);
        cache.insert("frame", 1);
        cache.insert("crop", 2);
        assert_eq!(cache.get(&"frame"), Some(1));
        cache.clear();
        assert_eq!(cache.get(&"frame"), None);
        assert_eq!(RecentCache::<u8, u8>::new(0).capacity, 1);
    }
}
