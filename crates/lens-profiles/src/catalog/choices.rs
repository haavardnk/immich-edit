use std::cmp::Reverse;

use super::Catalog;
use super::matching::{Match, crop_score, native_mount};
use crate::capture::Capture;
use crate::model::{Camera, Lens};

#[derive(Debug, Clone, Copy)]
pub struct Choice<'a> {
    pub lens: &'a Lens,
    pub name: &'a str,
    pub adapted: bool,
}

type Rank = (bool, Reverse<i32>, usize);

impl Catalog {
    pub fn compatible(&self, capture: &Capture) -> Vec<Choice<'_>> {
        let body = self.body(capture).map(|body| body.camera);
        let mut ranked: Vec<(Rank, Choice)> = self
            .entries()
            .filter_map(|entry| {
                let rank = rank(body.as_ref(), entry.lens)?;
                Some((
                    rank,
                    Choice {
                        lens: entry.lens,
                        name: entry.display,
                        adapted: rank.0,
                    },
                ))
            })
            .collect();
        ranked.sort_by(|(a_rank, a), (b_rank, b)| a.name.cmp(b.name).then(a_rank.cmp(b_rank)));
        ranked.dedup_by(|(_, later), (_, kept)| later.name == kept.name);
        let mut choices: Vec<Choice> = ranked.into_iter().map(|(_, choice)| choice).collect();
        choices.sort_by_cached_key(|choice| (choice.adapted, choice.name.to_lowercase()));
        choices
    }

    pub fn by_name(&self, capture: &Capture, name: &str) -> Option<Match<'_>> {
        let body = self.body(capture).map(|body| body.camera);
        let lens = self
            .entries()
            .filter(|entry| entry.display == name)
            .filter_map(|entry| Some((rank(body.as_ref(), entry.lens)?, entry.lens)))
            .min_by_key(|(rank, _)| *rank)
            .map(|(_, lens)| lens)?;
        Some(Match {
            lens,
            crop: body.map(|body| body.crop),
        })
    }
}

fn rank(body: Option<&Camera>, lens: &Lens) -> Option<Rank> {
    let length = lens.model.primary.len();
    let Some(body) = body else {
        return Some((false, Reverse(0), length));
    };
    let adapted = !lens.mounts.is_empty() && !native_mount(body, lens);
    let fits = if body.fixed_lens() {
        native_mount(body, lens)
    } else {
        !lens.built_in()
    };
    if !fits {
        return None;
    }
    Some((adapted, Reverse(crop_score(body, lens)?), length))
}
