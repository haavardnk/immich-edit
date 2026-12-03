use std::cmp::Reverse;
use std::sync::OnceLock;

use crate::database::Database;
use crate::model::{Camera, Lens, Localized};
use crate::names::{maker_key, same_maker, words};

mod choices;
mod conflicts;
mod fuzzy;
mod matching;
mod query;

pub use choices::Choice;
pub use matching::Match;

const EXACT_SCORE: i32 = 100;

pub struct Catalog {
    database: Database,
    makers: Vec<Vec<String>>,
    entries: Vec<Names>,
}

struct Names {
    display: String,
    names: Vec<Name>,
}

struct Name {
    text: String,
    fuzzy: Vec<String>,
    words: Vec<String>,
}

#[derive(Clone, Copy)]
struct Entry<'a> {
    lens: &'a Lens,
    display: &'a str,
    names: &'a [Name],
}

struct CameraMatch<'a> {
    camera: &'a Camera,
    exact: bool,
}

impl Catalog {
    pub fn new(database: Database) -> Self {
        let mut makers: Vec<Vec<String>> = database
            .lenses
            .iter()
            .flat_map(|lens| lens.maker.all())
            .map(maker_key)
            .filter(|key| !key.is_empty())
            .collect();
        makers.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        makers.dedup();
        let entries = database
            .lenses
            .iter()
            .map(|lens| Names {
                display: lens.display_name(),
                names: lens
                    .model
                    .all()
                    .map(|text| Name {
                        text: text.to_string(),
                        fuzzy: fuzzy::tokens(text),
                        words: words(text),
                    })
                    .collect(),
            })
            .collect();
        Self {
            database,
            makers,
            entries,
        }
    }

    pub fn bundled() -> &'static Self {
        static BUNDLED: OnceLock<Catalog> = OnceLock::new();
        BUNDLED.get_or_init(|| Self::new(Database::bundled()))
    }

    pub fn database(&self) -> &Database {
        &self.database
    }

    pub fn lenses(&self) -> &[Lens] {
        &self.database.lenses
    }

    fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
        self.database
            .lenses
            .iter()
            .zip(&self.entries)
            .map(|(lens, names)| Entry {
                lens,
                display: &names.display,
                names: &names.names,
            })
    }

    fn camera(&self, make: Option<&str>, model: &str) -> Option<CameraMatch<'_>> {
        let model_tokens = fuzzy::tokens(model);
        let make_key = make.map(maker_key).filter(|key| !key.is_empty());
        self.database
            .cameras
            .iter()
            .filter(|camera| {
                make_key
                    .as_ref()
                    .is_none_or(|key| made_by(&camera.maker, key))
            })
            .map(|camera| {
                let score = camera
                    .model
                    .all()
                    .map(|name| fuzzy::score(&model_tokens, &fuzzy::tokens(name)))
                    .max()
                    .unwrap_or(0);
                (score, camera)
            })
            .filter(|(score, _)| *score > 0)
            .min_by_key(|(score, _)| Reverse(*score))
            .map(|(score, camera)| CameraMatch {
                camera,
                exact: score == EXACT_SCORE,
            })
    }

    fn leading_maker(&self, text: &str) -> Option<(&[String], usize)> {
        let text_words = words(text);
        self.makers
            .iter()
            .find(|key| text_words.starts_with(key))
            .map(|key| (key.as_slice(), key.len()))
    }
}

fn made_by(maker: &Localized, key: &[String]) -> bool {
    maker.all().any(|maker| same_maker(&maker_key(maker), key))
}

impl Entry<'_> {
    fn has_maker(&self, key: &[String]) -> bool {
        made_by(&self.lens.maker, key) || self.names.iter().any(|name| name.words.starts_with(key))
    }

    fn texts(&self) -> impl Iterator<Item = &str> + Clone {
        self.names.iter().map(|name| name.text.as_str())
    }
}
