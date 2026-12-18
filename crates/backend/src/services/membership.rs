use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures_util::{StreamExt, stream};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::error::AppError;
use crate::immich::dto::{AlbumSummary, TagSummary};
use crate::immich::{ImmichClient, ImmichError, ImmichResult};
use crate::services::ttl_cache::TtlCache;

const CACHE_CAP: NonZeroUsize = NonZeroUsize::new(4096).unwrap();
const CACHE_TTL: Duration = Duration::from_secs(60);
const CONCURRENCY: usize = 8;
const FETCH_PERMITS: usize = 16;

pub trait Source {
    type Value: Clone + Send + Sync + 'static;

    fn fetch(
        immich: &ImmichClient,
        asset: Uuid,
    ) -> impl Future<Output = ImmichResult<Self::Value>> + Send;
}

pub struct Albums;

impl Source for Albums {
    type Value = Vec<AlbumSummary>;

    async fn fetch(immich: &ImmichClient, asset: Uuid) -> ImmichResult<Self::Value> {
        unreadable_as_empty(immich.albums_with_asset(asset).await)
    }
}

pub struct Tags;

impl Source for Tags {
    type Value = Vec<TagSummary>;

    async fn fetch(immich: &ImmichClient, asset: Uuid) -> ImmichResult<Self::Value> {
        unreadable_as_empty(immich.asset(asset).await.map(|detail| detail.tags))
    }
}

impl Tags {
    async fn fetch_all(
        immich: &ImmichClient,
        assets: &[Uuid],
    ) -> ImmichResult<BTreeMap<Uuid, Vec<TagSummary>>> {
        let (library, found) = tokio::try_join!(immich.list_tags(), immich.tags_of_assets(assets))?;
        let by_id: HashMap<Uuid, &TagSummary> = library.iter().map(|tag| (tag.id, tag)).collect();
        let mut tagged: BTreeMap<Uuid, Vec<TagSummary>> =
            assets.iter().map(|&asset| (asset, Vec::new())).collect();
        for entry in found {
            let Some(&tag) = by_id.get(&entry.tag_id) else {
                continue;
            };
            for asset in entry.asset_ids {
                if let Some(tags) = tagged.get_mut(&asset) {
                    tags.push(tag.clone());
                }
            }
        }
        Ok(tagged)
    }
}

fn unreadable_as_empty<T: Default>(result: ImmichResult<T>) -> ImmichResult<T> {
    match result {
        Err(ImmichError::NotFound | ImmichError::Rejected { status: 400, .. }) => Ok(T::default()),
        other => other,
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    generation: u64,
    server_epoch: i64,
    owner: Uuid,
    asset: Uuid,
}

pub struct MembershipCache<S: Source> {
    stored: TtlCache<Key, S::Value>,
    generation: Arc<AtomicU64>,
    permits: Arc<Semaphore>,
}

impl<S: Source> Clone for MembershipCache<S> {
    fn clone(&self) -> Self {
        Self {
            stored: self.stored.clone(),
            generation: self.generation.clone(),
            permits: self.permits.clone(),
        }
    }
}

#[derive(Clone)]
pub struct Memberships {
    albums: MembershipCache<Albums>,
    tags: MembershipCache<Tags>,
}

fn shared_caches<A: Source, B: Source>(permits: usize) -> (MembershipCache<A>, MembershipCache<B>) {
    let permits = Arc::new(Semaphore::new(permits));
    (
        MembershipCache::new(permits.clone()),
        MembershipCache::new(permits),
    )
}

impl Default for Memberships {
    fn default() -> Self {
        let (albums, tags) = shared_caches(FETCH_PERMITS);
        Self { albums, tags }
    }
}

impl Memberships {
    pub fn invalidate(&self) {
        self.albums.invalidate();
        self.tags.invalidate();
    }

    pub fn albums(&self) -> &MembershipCache<Albums> {
        &self.albums
    }

    pub fn tags(&self) -> &MembershipCache<Tags> {
        &self.tags
    }
}

pub struct Reader<'a> {
    pub immich: &'a ImmichClient,
    pub server_epoch: i64,
    pub owner: Uuid,
}

impl<S: Source> MembershipCache<S> {
    fn new(permits: Arc<Semaphore>) -> Self {
        Self {
            stored: TtlCache::new(CACHE_CAP, CACHE_TTL),
            generation: Arc::default(),
            permits,
        }
    }

    fn invalidate(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    pub async fn of(
        &self,
        reader: Reader<'_>,
        assets: Vec<Uuid>,
    ) -> Result<BTreeMap<Uuid, S::Value>, AppError> {
        let generation = self.generation.load(Ordering::SeqCst);
        let reader = &reader;
        let looked_up = stream::iter(assets)
            .map(|asset| {
                let key = self.key(reader, generation, asset);
                async move { (asset, self.lookup(reader.immich, key).await) }
            })
            .buffer_unordered(CONCURRENCY)
            .collect()
            .await;
        answered(looked_up)
    }

    fn key(&self, reader: &Reader<'_>, generation: u64, asset: Uuid) -> Key {
        Key {
            generation,
            server_epoch: reader.server_epoch,
            owner: reader.owner,
            asset,
        }
    }

    async fn lookup(&self, immich: &ImmichClient, key: Key) -> Result<S::Value, AppError> {
        if let Some(hit) = self.stored.get(&key).await {
            return Ok(hit);
        }
        let _permit = self
            .permits
            .acquire()
            .await
            .map_err(|error| AppError::internal("membership fetch permits closed", &error))?;
        if let Some(hit) = self.stored.get(&key).await {
            return Ok(hit);
        }
        let value = S::fetch(immich, key.asset).await?;
        self.stored.put(key, value.clone()).await;
        Ok(value)
    }
}

impl MembershipCache<Tags> {
    pub async fn of_all(
        &self,
        reader: Reader<'_>,
        assets: Vec<Uuid>,
    ) -> Result<BTreeMap<Uuid, Vec<TagSummary>>, AppError> {
        let generation = self.generation.load(Ordering::SeqCst);
        let mut found = BTreeMap::new();
        let mut missing = Vec::new();
        for asset in assets {
            match self.stored.get(&self.key(&reader, generation, asset)).await {
                Some(hit) => {
                    found.insert(asset, hit);
                }
                None => missing.push(asset),
            }
        }
        if missing.is_empty() {
            return Ok(found);
        }
        let fetched = {
            let _permit =
                self.permits.acquire().await.map_err(|error| {
                    AppError::internal("membership fetch permits closed", &error)
                })?;
            Tags::fetch_all(reader.immich, &missing).await
        };
        let fetched = match fetched {
            Ok(fetched) => fetched,
            Err(ImmichError::Rejected { status: 400, .. }) => {
                return with_cached(found, self.of(reader, missing).await);
            }
            Err(error) => return with_cached(found, Err(error.into())),
        };
        for (asset, tags) in fetched {
            let key = self.key(&reader, generation, asset);
            self.stored.put(key, tags.clone()).await;
            found.insert(asset, tags);
        }
        Ok(found)
    }
}

fn with_cached<V>(
    mut cached: BTreeMap<Uuid, V>,
    fetched: Result<BTreeMap<Uuid, V>, AppError>,
) -> Result<BTreeMap<Uuid, V>, AppError> {
    match fetched {
        Ok(fetched) => {
            cached.extend(fetched);
            Ok(cached)
        }
        Err(error) if cached.is_empty() => Err(error),
        Err(error) => {
            tracing::warn!(%error, "membership lookups failed");
            Ok(cached)
        }
    }
}

fn answered<V>(looked_up: Vec<(Uuid, Result<V, AppError>)>) -> Result<BTreeMap<Uuid, V>, AppError> {
    let mut found = BTreeMap::new();
    let mut failures = Vec::new();
    for (asset, result) in looked_up {
        match result {
            Ok(value) => {
                found.insert(asset, value);
            }
            Err(error) => failures.push(error),
        }
    }
    let failed = failures.len();
    match failures.into_iter().next() {
        Some(error) if found.is_empty() => Err(error),
        Some(error) => {
            tracing::warn!(failed, %error, "membership lookups failed");
            Ok(found)
        }
        None => Ok(found),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use url::Url;

    use super::*;
    use crate::immich::client::{ClientTimeout, ImmichAuth};

    thread_local! {
        static IN_FLIGHT: Cell<usize> = const { Cell::new(0) };
        static PEAK: Cell<usize> = const { Cell::new(0) };
        static CALLS: Cell<usize> = const { Cell::new(0) };
    }

    struct Counted;

    impl Source for Counted {
        type Value = u32;

        async fn fetch(_: &ImmichClient, _: Uuid) -> ImmichResult<u32> {
            let now = IN_FLIGHT.get() + 1;
            IN_FLIGHT.set(now);
            PEAK.set(PEAK.get().max(now));
            CALLS.set(CALLS.get() + 1);
            for _ in 0..4 {
                tokio::task::yield_now().await;
            }
            IN_FLIGHT.set(IN_FLIGHT.get() - 1);
            Ok(0)
        }
    }

    fn client() -> ImmichClient {
        ImmichClient::with_auth(
            Url::parse("http://127.0.0.1:9").unwrap(),
            ImmichAuth::ApiKey("key".into()),
            ClientTimeout::Total(Duration::from_secs(1)),
            None,
        )
        .unwrap()
    }

    fn reader(immich: &ImmichClient) -> Reader<'_> {
        Reader {
            immich,
            server_epoch: 1,
            owner: Uuid::from_u128(7),
        }
    }

    fn reset_counts() {
        IN_FLIGHT.set(0);
        PEAK.set(0);
        CALLS.set(0);
    }

    fn assets(offset: u128) -> Vec<Uuid> {
        (0..20).map(|n| Uuid::from_u128(offset + n)).collect()
    }

    #[tokio::test]
    async fn caches_sharing_permits_bound_fetches_across_requests() {
        reset_counts();
        let (first, second) = shared_caches::<Counted, Counted>(3);
        let immich = client();

        let (a, b) = tokio::join!(
            first.of(reader(&immich), assets(100)),
            second.of(reader(&immich), assets(200)),
        );

        assert_eq!(a.unwrap().len(), 20);
        assert_eq!(b.unwrap().len(), 20);
        assert_eq!(CALLS.get(), 40);
        assert_eq!(PEAK.get(), 3);
    }

    #[tokio::test]
    async fn a_queued_lookup_reuses_what_was_fetched_while_it_waited() {
        reset_counts();
        let (cache, _) = shared_caches::<Counted, Counted>(1);
        let immich = client();

        let (a, b) = tokio::join!(
            cache.of(reader(&immich), assets(300)),
            cache.of(reader(&immich), assets(300)),
        );

        assert_eq!(a.unwrap().len(), 20);
        assert_eq!(b.unwrap().len(), 20);
        assert_eq!(CALLS.get(), 20);
    }
}
