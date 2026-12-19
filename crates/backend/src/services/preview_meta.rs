use std::num::NonZeroUsize;
use std::sync::Arc;

use lru::LruCache;
use raw_pipeline::hdr::{HdrHistogram, SourceHdrInfo};
use raw_pipeline::histogram::Histogram;
use serde::Serialize;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::asset_key::AssetKey;

const DEFAULT_CAP: usize = 512;

#[derive(Debug, Clone, Serialize)]
pub struct PreviewMeta {
    #[serde(skip)]
    pub owner: Uuid,
    pub asset_id: AssetKey,
    pub width: u32,
    pub height: u32,
    pub source_w: u32,
    pub source_h: u32,
    pub renderer: String,
    pub is_raw: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_hdr: Option<SourceHdrInfo>,
    pub histogram: Histogram,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linear_histogram: Option<Histogram>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hdr_histogram: Option<HdrHistogram>,
    pub has_scopes: bool,
}

#[derive(Clone)]
pub struct PreviewMetaStore {
    inner: Arc<Mutex<LruCache<Uuid, PreviewMeta>>>,
}

impl Default for PreviewMetaStore {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_CAP)
    }
}

impl PreviewMetaStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(cap: usize) -> Self {
        let n = NonZeroUsize::new(cap.max(1)).unwrap();
        Self {
            inner: Arc::new(Mutex::new(LruCache::new(n))),
        }
    }

    pub async fn put(&self, id: Uuid, meta: PreviewMeta) {
        self.inner.lock().await.put(id, meta);
    }

    pub async fn get(&self, id: Uuid) -> Option<PreviewMeta> {
        self.inner.lock().await.get(&id).cloned()
    }

    pub async fn get_owned(
        &self,
        id: Uuid,
        owner: Uuid,
        asset_id: AssetKey,
    ) -> Option<PreviewMeta> {
        self.get(id)
            .await
            .filter(|meta| meta.owner == owner && meta.asset_id == asset_id)
    }

    pub async fn clear(&self) {
        self.inner.lock().await.clear();
    }

    #[cfg(test)]
    async fn len(&self) -> usize {
        self.inner.lock().await.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raw_pipeline::histogram::Histogram;

    fn meta() -> PreviewMeta {
        PreviewMeta {
            owner: Uuid::nil(),
            asset_id: AssetKey::master(Uuid::new_v4()),
            width: 1,
            height: 1,
            source_w: 1,
            source_h: 1,
            renderer: "cpu".into(),
            is_raw: true,
            source_hdr: None,
            histogram: Histogram::from_rgb_u8(&[0, 0, 0], 1, 1),
            linear_histogram: None,
            hdr_histogram: None,
            has_scopes: false,
        }
    }

    #[tokio::test]
    async fn lru_caps_count() {
        let store = PreviewMetaStore::with_capacity(8);
        for _ in 0..64 {
            store.put(Uuid::new_v4(), meta()).await;
        }
        let n = store.len().await;
        if n != 8 {
            panic!("expected 8, got {n}");
        }
    }

    #[tokio::test]
    async fn lru_evicts_oldest() {
        let store = PreviewMetaStore::with_capacity(2);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();
        store.put(a, meta()).await;
        store.put(b, meta()).await;
        store.put(c, meta()).await;
        if store.get(a).await.is_some() {
            panic!("oldest should be evicted");
        }
        if store.get(b).await.is_none() || store.get(c).await.is_none() {
            panic!("recent entries should remain");
        }
    }
}
