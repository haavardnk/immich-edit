use std::cmp::Reverse;
use std::ops::RangeInclusive;

use super::conflicts::{
    covers, feature_conflict, generation_conflict, line_conflict, mount_line_conflict,
    spec_conflict,
};
use super::query::{self, ALTERNATIVE_SEPARATOR, Alternative};
use super::{CameraMatch, Catalog, Entry, fuzzy, made_by};
use crate::capture::Capture;
use crate::model::{Camera, Lens};
use crate::names::{close, converted, focal_range, generations, max_aperture};

pub(super) const MIN_CROP_RATIO: f32 = 0.96;
const CROP_MODE_RATIOS: RangeInclusive<f32> = 1.3..=2.0;
const FULL_FRAME_TOLERANCE: f32 = 0.05;
const CROP_BONUS: i32 = 10;
const CROP_PENALTY_SCALE: f32 = 20.0;
const NATIVE_MOUNT_BONUS: i32 = 10;
const COMPAT_MOUNT_BONUS: i32 = 9;

#[derive(Debug, Clone, Copy)]
pub struct Match<'a> {
    pub lens: &'a Lens,
    pub crop: Option<f32>,
}

#[derive(Clone, Copy, PartialEq)]
enum Tier {
    Native,
    Adapted,
}

pub(super) struct Body<'a> {
    pub(super) found: CameraMatch<'a>,
    pub(super) camera: Camera,
}

impl Catalog {
    pub fn find(&self, capture: &Capture) -> Option<Match<'_>> {
        let body = self.body(capture);
        let camera = body.as_ref().map(|body| &body.camera);
        let lens = lens_names(capture)
            .into_iter()
            .find_map(|name| self.by_lens_name(camera, name, capture))
            .or_else(|| {
                body.as_ref()
                    .filter(|body| body.found.exact && body.camera.fixed_lens())
                    .and_then(|body| self.built_in(&body.camera))
            })?;
        Some(Match {
            lens,
            crop: camera.map(|camera| camera.crop),
        })
    }

    pub(super) fn body(&self, capture: &Capture) -> Option<Body<'_>> {
        let model = capture
            .model
            .as_deref()
            .filter(|model| !model.trim().is_empty())?;
        let found = self.camera(capture.make.as_deref(), model)?;
        let camera = Camera {
            crop: crop_mode(found.camera, capture).unwrap_or(found.camera.crop),
            ..found.camera.clone()
        };
        Some(Body { found, camera })
    }

    fn by_lens_name(&self, body: Option<&Camera>, name: &str, capture: &Capture) -> Option<&Lens> {
        let alternatives = query::parse(self, name, capture.focal, capture.aperture);
        let mut resolved = alternatives
            .iter()
            .map(|alternative| self.resolve(body, alternative));
        let first = resolved.next()??;
        resolved
            .all(|entry| entry.is_some_and(|entry| entry.display == first.display))
            .then_some(first.lens)
    }

    fn resolve(&self, body: Option<&Camera>, alternative: &Alternative) -> Option<Entry<'_>> {
        self.best_named(body, alternative, Tier::Native)
            .or_else(|| {
                body.filter(|body| !body.fixed_lens())
                    .and_then(|body| self.best_named(Some(body), alternative, Tier::Adapted))
            })
            .or_else(|| body.and_then(|body| self.by_spec(body, alternative)))
    }

    fn best_named(
        &self,
        body: Option<&Camera>,
        alternative: &Alternative,
        tier: Tier,
    ) -> Option<Entry<'_>> {
        let patterns: Vec<Vec<String>> = alternative
            .variants
            .iter()
            .map(|variant| fuzzy::tokens(variant))
            .collect();
        self.entries()
            .filter_map(|entry| {
                let name = name_score(&patterns, entry, alternative);
                let fit = (name > 0).then(|| self.fit_score(body, entry, alternative, tier))??;
                Some((name + fit, entry))
            })
            .min_by(|(a_score, a), (b_score, b)| {
                Reverse(*a_score)
                    .cmp(&Reverse(*b_score))
                    .then(a.lens.crop.total_cmp(&b.lens.crop))
                    .then(a.lens.model.primary.len().cmp(&b.lens.model.primary.len()))
            })
            .map(|(_, entry)| entry)
    }

    fn fit_score(
        &self,
        body: Option<&Camera>,
        entry: Entry,
        alternative: &Alternative,
        tier: Tier,
    ) -> Option<i32> {
        if let Some(maker) = &alternative.maker
            && !entry.has_maker(maker)
        {
            return None;
        }
        let Some(body) = body else {
            return Some(0);
        };
        let mount = match tier {
            Tier::Native => self.mount_score(body, entry.lens)?,
            Tier::Adapted => (!entry.lens.built_in()).then_some(0)?,
        };
        Some(mount + crop_score(body, entry.lens)?)
    }

    pub(super) fn mount_score(&self, camera: &Camera, lens: &Lens) -> Option<i32> {
        if lens.mounts.is_empty() {
            return Some(0);
        }
        if native_mount(camera, lens) {
            return Some(NATIVE_MOUNT_BONUS);
        }
        let compat = self.database.compat_mounts(&camera.mount);
        lens.mounts
            .iter()
            .any(|mount| compat.contains(mount))
            .then_some(COMPAT_MOUNT_BONUS)
    }

    fn by_spec(&self, camera: &Camera, alternative: &Alternative) -> Option<Entry<'_>> {
        let matches: Vec<(i32, Entry)> = self
            .entries()
            .filter(|&entry| spec_matches(camera, entry, alternative))
            .filter_map(|entry| crop_score(camera, entry.lens).map(|score| (score, entry)))
            .collect();
        let &(_, best) = matches
            .iter()
            .min_by_key(|(score, entry)| (Reverse(*score), entry.lens.model.primary.len()))?;
        matches
            .iter()
            .all(|(_, entry)| entry.display == best.display)
            .then_some(best)
    }

    fn built_in(&self, camera: &Camera) -> Option<&Lens> {
        self.lenses()
            .iter()
            .filter(|lens| native_mount(camera, lens))
            .filter_map(|lens| crop_score(camera, lens).map(|score| (score, lens)))
            .min_by_key(|(score, lens)| (Reverse(*score), lens.model.primary.len()))
            .map(|(_, lens)| lens)
    }
}

fn crop_mode(camera: &Camera, capture: &Capture) -> Option<f32> {
    let (Some(focal_35), Some(focal)) = (capture.focal_35, capture.focal) else {
        return None;
    };
    if camera.fixed_lens() || (camera.crop - 1.0).abs() >= FULL_FRAME_TOLERANCE {
        return None;
    }
    let crop = focal_35 / focal;
    CROP_MODE_RATIOS
        .contains(&(crop / camera.crop))
        .then_some(crop)
}

fn lens_names(capture: &Capture) -> Vec<&str> {
    let mut names: Vec<&str> = [capture.lens.as_deref(), capture.raw_lens.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|name| known(name))
        .collect();
    names.dedup();
    names.sort_by_key(|name| name.contains(ALTERNATIVE_SEPARATOR));
    names
}

fn known(name: &str) -> bool {
    !name.is_empty() && !name.starts_with("Unknown") && !name.chars().all(|c| c == '-')
}

fn name_score(patterns: &[Vec<String>], entry: Entry, alternative: &Alternative) -> i32 {
    let scores: Vec<i32> = entry
        .names
        .iter()
        .map(|name| {
            patterns
                .iter()
                .map(|pattern| fuzzy::score(pattern, &name.fuzzy))
                .max()
                .unwrap_or(0)
        })
        .collect();
    if scores.iter().all(|score| *score == 0)
        || entry
            .texts()
            .any(|name| line_conflict(&alternative.text, name))
    {
        return 0;
    }
    let maker = alternative.maker.as_deref().unwrap_or_default();
    entry
        .texts()
        .zip(scores)
        .filter(|&(name, score)| score > 0 && !name_conflict(alternative, name, maker))
        .map(|(_, score)| score)
        .max()
        .unwrap_or(0)
}

fn name_conflict(alternative: &Alternative, name: &str, maker: &[String]) -> bool {
    generation_conflict(&alternative.words, name)
        || spec_conflict(&alternative.text, name, maker)
        || feature_conflict(&alternative.words, name)
        || converted(name) != alternative.converted
}

pub(super) fn native_mount(camera: &Camera, lens: &Lens) -> bool {
    lens.mounts.contains(&camera.mount)
}

pub(super) fn crop_score(camera: &Camera, lens: &Lens) -> Option<i32> {
    if camera.crop <= 0.0 || lens.crop <= 0.0 {
        return Some(0);
    }
    let ratio = camera.crop / lens.crop;
    if ratio < MIN_CROP_RATIO {
        return None;
    }
    let penalty = ((ratio - 1.0).abs() * CROP_PENALTY_SCALE).round() as i32;
    Some(CROP_BONUS - penalty.min(CROP_BONUS))
}

fn spec_matches(camera: &Camera, entry: Entry, alternative: &Alternative) -> bool {
    let (Some(maker), Some((min, max)), Some(aperture)) =
        (&alternative.maker, alternative.focal, alternative.aperture)
    else {
        return false;
    };
    let lens = entry.lens;
    if !native_mount(camera, lens) || made_by(&camera.maker, maker) || !entry.has_maker(maker) {
        return false;
    }
    let names = entry.texts();
    let Some((lens_min, lens_max)) = names
        .clone()
        .find_map(focal_range)
        .or(lens.focal.map(|range| (range.min, range.max)))
    else {
        return false;
    };
    let Some(lens_aperture) = names.clone().find_map(max_aperture).or(lens.aperture) else {
        return false;
    };
    let name_words = entry.names.iter().flat_map(|name| &name.words);
    close(min, lens_min)
        && close(max, lens_max)
        && close(aperture, lens_aperture)
        && generations(&alternative.words)
            .iter()
            .all(|generation| name_words.clone().any(|word| word == generation))
        && names.clone().all(|name| {
            covers(&alternative.words, name, maker)
                && !line_conflict(&alternative.text, name)
                && !name_conflict(alternative, name, maker)
                && !mount_line_conflict(&alternative.words, name)
        })
}
