use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lens_profiles::Capture;
use little_exif::metadata::Metadata;
use lru::LruCache;
use raw_pipeline::edits::LensEdits;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::immich::ImmichClient;
use crate::lens_profile;

use super::RenderIdentity;

const CACHE_CAP: NonZeroUsize = NonZeroUsize::new(4096).unwrap();

type LensKey = (RenderIdentity, Uuid);

pub struct LensSource<'a> {
    pub identity: RenderIdentity,
    pub immich: &'a ImmichClient,
    pub source: Uuid,
    pub raw: Option<&'a Metadata>,
    pub automatic: bool,
}

#[derive(Clone)]
pub struct LensProfiles {
    cache: Arc<Mutex<LruCache<LensKey, Capture>>>,
    auto: Arc<AtomicBool>,
}

impl Default for LensProfiles {
    fn default() -> Self {
        Self {
            cache: Arc::new(Mutex::new(LruCache::new(CACHE_CAP))),
            auto: Arc::new(AtomicBool::new(true)),
        }
    }
}

impl LensProfiles {
    pub fn auto(&self) -> bool {
        self.auto.load(Ordering::Relaxed)
    }

    pub fn set_auto(&self, enabled: bool) {
        self.auto.store(enabled, Ordering::Relaxed);
    }

    pub async fn resolve(&self, from: LensSource<'_>, lens: LensEdits) -> LensEdits {
        if let Some(name) = lens.profile_lens.clone() {
            let Some(capture) = self.capture(&from).await else {
                return lens;
            };
            return lens_profile::apply_pick(lens, &lens_profile::lookup(&capture, Some(&name)));
        }
        if lens.profile_enabled.is_some() || !from.automatic || !self.auto() {
            return lens;
        }
        let Some(capture) = self.capture(&from).await else {
            return lens;
        };
        lens_profile::apply_auto(lens, lens_profile::lookup(&capture, None).edits.as_ref())
    }

    async fn capture(&self, from: &LensSource<'_>) -> Option<Capture> {
        let key = (from.identity, from.source);
        if let Some(capture) = self.cache.lock().await.get(&key) {
            return Some(capture.clone());
        }
        let asset = match from.immich.asset(from.source).await {
            Ok(asset) => asset,
            Err(e) => {
                tracing::warn!(error = %e, "lens resolve: asset lookup failed");
                return None;
            }
        };
        let capture = lens_profile::capture(asset.exif_info.as_ref(), from.raw);
        self.cache.lock().await.put(key, capture.clone());
        Some(capture)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use url::Url;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::immich::client::{ClientTimeout, ImmichAuth};

    async fn sony_asset(expected_lookups: u64) -> (MockServer, ImmichClient, Uuid) {
        let server = MockServer::start().await;
        let source = Uuid::new_v4();
        Mock::given(method("GET"))
            .and(path(format!("/api/assets/{source}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": source,
                "exifInfo": { "make": "SONY", "model": "ILCE-7M3", "lensModel": "FE 35mm F1.8" },
            })))
            .expect(expected_lookups)
            .mount(&server)
            .await;
        let immich = ImmichClient::with_auth(
            Url::parse(&server.uri()).unwrap(),
            ImmichAuth::ApiKey("key".into()),
            ClientTimeout::Total(Duration::from_secs(5)),
            None,
        )
        .unwrap();
        (server, immich, source)
    }

    fn from(immich: &ImmichClient, source: Uuid, identity: RenderIdentity) -> LensSource<'_> {
        LensSource {
            identity,
            immich,
            source,
            raw: None,
            automatic: true,
        }
    }

    fn identity() -> RenderIdentity {
        RenderIdentity {
            owner: Uuid::new_v4(),
            server_epoch: 1,
        }
    }

    #[tokio::test]
    async fn instance_opt_out_leaves_unset_profiles_off() {
        let (server, immich, source) = sony_asset(0).await;
        let profiles = LensProfiles::default();
        profiles.set_auto(false);
        let lens = profiles
            .resolve(from(&immich, source, identity()), LensEdits::default())
            .await;
        assert_eq!(lens.profile_enabled, None);
        assert_eq!(lens.k1, 0.0);
        server.verify().await;
    }

    #[tokio::test]
    async fn instance_default_applies_matched_profile() {
        let (server, immich, source) = sony_asset(1).await;
        let lens = LensProfiles::default()
            .resolve(from(&immich, source, identity()), LensEdits::default())
            .await;
        assert_eq!(lens.profile_enabled, Some(true));
        server.verify().await;
    }

    #[tokio::test]
    async fn profiles_are_cached_per_render_identity() {
        let (server, immich, source) = sony_asset(2).await;
        let profiles = LensProfiles::default();
        let first = identity();
        let second = RenderIdentity {
            server_epoch: 2,
            ..first
        };
        for identity in [first, first, second, second] {
            profiles
                .resolve(from(&immich, source, identity), LensEdits::default())
                .await;
        }
        server.verify().await;
    }

    fn sony_capture() -> Capture {
        Capture {
            make: Some("SONY".into()),
            model: Some("ILCE-7M3".into()),
            lens: Some("FE 35mm F1.8".into()),
            ..Capture::default()
        }
    }

    fn sigma_pick() -> (String, lens_profile::LensProfileMatch) {
        let capture = sony_capture();
        let name = lens_profile::choices(&capture)
            .into_iter()
            .find(|choice| choice.name.starts_with("Sigma 24-70mm") && !choice.adapted)
            .expect("a native Sigma zoom for Sony E")
            .name;
        let found = lens_profile::lookup(&capture, Some(&name));
        assert!(found.picked);
        (name, found)
    }

    #[tokio::test]
    async fn a_pick_resolves_for_the_photo_even_when_auto_is_off() {
        let (server, immich, source) = sony_asset(1).await;
        let (name, found) = sigma_pick();
        let profiles = LensProfiles::default();
        profiles.set_auto(false);
        let stale = LensEdits {
            profile_enabled: Some(true),
            profile_lens: Some(name),
            k1: 0.5,
            ..LensEdits::default()
        };
        let from = LensSource {
            automatic: false,
            ..from(&immich, source, identity())
        };
        let lens = profiles.resolve(from, stale).await;
        assert_eq!(lens.profile_enabled, Some(true));
        assert_eq!(lens.k1, found.edits.expect("Sigma coefficients").k1);
        server.verify().await;
    }

    #[tokio::test]
    async fn a_pick_is_never_replaced_by_the_automatic_profile() {
        let (server, immich, source) = sony_asset(1).await;
        let (name, found) = sigma_pick();
        let auto = lens_profile::lookup(&sony_capture(), None);
        assert_ne!(auto.edits, found.edits);
        let picked = LensEdits {
            profile_lens: Some(name),
            ..LensEdits::default()
        };
        let lens = LensProfiles::default()
            .resolve(from(&immich, source, identity()), picked)
            .await;
        assert_eq!(lens.profile_enabled, None);
        assert!(!lens.constrain_crop);
        assert_eq!(lens.k1, found.edits.expect("Sigma coefficients").k1);
        server.verify().await;
    }
}
