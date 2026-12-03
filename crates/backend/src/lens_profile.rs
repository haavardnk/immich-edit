use std::num::NonZeroUsize;
use std::sync::{LazyLock, Mutex};

use lens_profiles::{Capture, Catalog, Corrections, Match, Setting};
use lru::LruCache;
use raw_pipeline::edits::LensEdits;

pub use capture::{capture, raw_metadata};

mod capture;

const CA_SCALE: f64 = 10000.0;

#[derive(Debug, Clone, PartialEq, serde::Serialize, Default)]
pub struct ProfileLensEdits {
    pub k1: f64,
    pub k2: f64,
    pub k3: f64,
    pub vk1: f64,
    pub vk2: f64,
    pub vk3: f64,
    pub ca_red_scale_x10000: f64,
    pub ca_blue_scale_x10000: f64,
}

#[derive(Debug, Clone, serde::Serialize, Default)]
pub struct LensProfileMatch {
    pub matched: bool,
    pub picked: bool,
    pub lens: Option<String>,
    pub focal_length: Option<f32>,
    pub aperture: Option<f32>,
    pub edits: Option<ProfileLensEdits>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LensChoice {
    pub name: String,
    pub maker: String,
    pub adapted: bool,
}

type LookupKey = (Capture, Option<String>);

const LOOKUP_CACHE_CAP: NonZeroUsize = NonZeroUsize::new(1024).unwrap();

static LOOKUPS: LazyLock<Mutex<LruCache<LookupKey, LensProfileMatch>>> =
    LazyLock::new(|| Mutex::new(LruCache::new(LOOKUP_CACHE_CAP)));

pub fn lookup(capture: &Capture, pick: Option<&str>) -> LensProfileMatch {
    let known = pick.filter(|name| Catalog::bundled().by_name(capture, name).is_some());
    if pick.is_some() && known.is_none() {
        return lookup(capture, None);
    }
    let key = (capture.clone(), known.map(str::to_string));
    if let Some(found) = cached(|cache| cache.get(&key).cloned()) {
        return found;
    }
    let found = uncached_lookup(capture, pick);
    cached(|cache| cache.put(key, found.clone()));
    found
}

pub fn choices(capture: &Capture) -> Vec<LensChoice> {
    Catalog::bundled()
        .compatible(capture)
        .into_iter()
        .map(|choice| LensChoice {
            name: choice.name.to_string(),
            maker: choice.lens.maker.english().to_string(),
            adapted: choice.adapted,
        })
        .collect()
}

fn cached<T>(f: impl FnOnce(&mut LruCache<LookupKey, LensProfileMatch>) -> T) -> T {
    f(&mut LOOKUPS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()))
}

fn uncached_lookup(capture: &Capture, pick: Option<&str>) -> LensProfileMatch {
    let catalog = Catalog::bundled();
    let picked = pick.and_then(|name| catalog.by_name(capture, name));
    let Some(found) = picked.or_else(|| catalog.find(capture)) else {
        log_unmatched(capture);
        return LensProfileMatch::default();
    };
    let focal = capture.focal.or(found.lens.focal.map(|focal| focal.min));
    let edits = focal
        .map(|focal| profile_edits(found, focal, capture))
        .filter(|edits| *edits != ProfileLensEdits::default());
    LensProfileMatch {
        matched: true,
        picked: picked.is_some(),
        lens: Some(found.lens.display_name()),
        focal_length: focal,
        aperture: capture.aperture,
        edits,
    }
}

fn log_unmatched(capture: &Capture) {
    if capture.lens.is_none() && capture.raw_lens.is_none() {
        return;
    }
    tracing::warn!(
        make = capture.make,
        model = capture.model,
        lens = capture.lens,
        raw_lens = capture.raw_lens,
        "lens_profile: no lens match"
    );
}

fn profile_edits(found: Match, focal: f32, capture: &Capture) -> ProfileLensEdits {
    let Corrections {
        distortion,
        tca,
        vignetting,
    } = found.lens.corrections(&Setting {
        focal,
        aperture: capture.aperture,
        distance: capture.distance,
        crop: found.crop,
    });
    let [k1, k2, k3] = distortion.unwrap_or_default();
    let [vk1, vk2, vk3] = vignetting.unwrap_or_default();
    let [red, blue] = tca.map_or([0.0; 2], |scales| {
        scales.map(|scale| (scale - 1.0) * CA_SCALE)
    });
    ProfileLensEdits {
        k1,
        k2,
        k3,
        vk1,
        vk2,
        vk3,
        ca_red_scale_x10000: red,
        ca_blue_scale_x10000: blue,
    }
}

pub fn reproject_lens(lens: LensEdits, capture: Option<&Capture>) -> LensEdits {
    let found = capture
        .map(|capture| lookup(capture, lens.profile_lens.as_deref()))
        .unwrap_or_default();
    let picked = found.picked;
    apply_pick(
        LensEdits {
            profile_lens: lens.profile_lens.clone().filter(|_| picked),
            ..lens
        },
        &found,
    )
}

pub fn apply_pick(lens: LensEdits, found: &LensProfileMatch) -> LensEdits {
    let profile = found.edits.clone().unwrap_or_default();
    LensEdits {
        k1: profile.k1,
        k2: profile.k2,
        k3: profile.k3,
        vk1: profile.vk1,
        vk2: profile.vk2,
        vk3: profile.vk3,
        ca_red_scale_x10000: profile.ca_red_scale_x10000,
        ca_blue_scale_x10000: profile.ca_blue_scale_x10000,
        ..lens
    }
}

pub fn apply_auto(lens: LensEdits, profile: Option<&ProfileLensEdits>) -> LensEdits {
    if lens.profile_enabled.is_some() {
        return lens;
    }
    let Some(profile) = profile else {
        return lens;
    };
    LensEdits {
        profile_enabled: Some(true),
        constrain_crop: true,
        k1: profile.k1,
        k2: profile.k2,
        k3: profile.k3,
        vk1: profile.vk1,
        vk2: profile.vk2,
        vk3: profile.vk3,
        ..lens
    }
}

#[cfg(test)]
mod tests;
