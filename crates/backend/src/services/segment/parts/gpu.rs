use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct PartsGpu(Arc<Mutex<Option<(String, bool)>>>);

impl PartsGpu {
    pub fn record(&self, install: &str, usable: bool) {
        *self.0.lock().unwrap() = Some((install.to_owned(), usable));
    }

    pub fn usable(&self, install: &str) -> Option<bool> {
        self.0
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(seen, _)| seen == install)
            .map(|(_, usable)| *usable)
    }

    pub fn forget(&self) {
        *self.0.lock().unwrap() = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verdict_belongs_to_one_install() {
        let gpu = PartsGpu::default();
        assert_eq!(gpu.usable("a"), None);
        gpu.record("a", false);
        assert_eq!(gpu.usable("a"), Some(false));
        assert_eq!(gpu.usable("b"), None);
        gpu.record("b", true);
        assert_eq!(gpu.usable("a"), None);
        assert_eq!(gpu.usable("b"), Some(true));
        gpu.forget();
        assert_eq!(gpu.usable("b"), None);
    }
}
