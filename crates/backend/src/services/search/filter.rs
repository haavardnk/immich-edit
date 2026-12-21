use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::services::search::ids::IdSet;
use crate::services::search::local_taken::LocalSpan;
use crate::services::search::pattern::literal;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowseFilter {
    pub scope: Option<Scope>,
    pub favorite: bool,
    pub not_in_album: bool,
    pub untagged: bool,
    pub no_people: bool,
    pub albums: IdSet,
    pub people: IdSet,
    pub tags: IdSet,
    pub visibility: Option<Visibility>,
    pub media: Option<MediaKind>,
    pub rating: Option<RatingMatch>,
    pub filename: Option<String>,
    pub filename_excludes: Option<String>,
    pub description: Option<String>,
    pub path: Option<String>,
    pub path_excludes: Option<String>,
    pub ocr: Option<String>,
    pub taken_after: Option<DateTime<Utc>>,
    pub taken_before: Option<DateTime<Utc>>,
    pub taken_local: Option<LocalSpan>,
    #[serde(skip)]
    pub taken_until: Option<DateTime<Utc>>,
    pub rejected: Option<Rejected>,
    pub label: Option<Label>,
    pub make: ExifMatch,
    pub model: ExifMatch,
    pub lens_model: ExifMatch,
    pub country: ExifMatch,
    pub state: ExifMatch,
    pub city: ExifMatch,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub added_after: Option<DateTime<Utc>>,
    pub added_before: Option<DateTime<Utc>>,
    #[serde(skip)]
    pub added_between: Option<(DateTime<Utc>, DateTime<Utc>)>,
    #[serde(skip)]
    pub updated_after: Option<DateTime<Utc>>,
}

impl BrowseFilter {
    pub fn exif_values(&self) -> [(&'static str, &ExifMatch); 6] {
        [
            ("make", &self.make),
            ("model", &self.model),
            ("lensModel", &self.lens_model),
            ("country", &self.country),
            ("state", &self.state),
            ("city", &self.city),
        ]
    }

    pub fn text_matches(&self) -> impl Iterator<Item = (TextField, &str)> {
        [
            (TextField::FileName, &self.filename),
            (TextField::Description, &self.description),
            (TextField::Path, &self.path),
            (TextField::Ocr, &self.ocr),
        ]
        .into_iter()
        .filter_map(|(field, text)| Some((field, text.as_deref()?.trim())))
        .filter(|(_, text)| !text.is_empty())
    }

    pub fn text_exclusions(&self) -> impl Iterator<Item = (TextField, &str)> {
        [
            (TextField::FileName, &self.filename_excludes),
            (TextField::Path, &self.path_excludes),
        ]
        .into_iter()
        .filter_map(|(field, text)| Some((field, text.as_deref()?.trim())))
        .filter(|(_, text)| !text.is_empty())
    }

    pub fn takes(
        &self,
        taken: DateTime<Utc>,
        added: Option<DateTime<Utc>>,
        updated: Option<DateTime<Utc>>,
    ) -> bool {
        let (added_after, added_before) = self.added_bounds();
        let added_in = match added {
            Some(at) => {
                added_after.is_none_or(|after| at >= after)
                    && added_before.is_none_or(|before| at <= before)
            }
            None => added_after.is_none() && added_before.is_none(),
        };
        let updated_in = match updated {
            Some(at) => self.updated_after.is_none_or(|after| at >= after),
            None => self.updated_after.is_none(),
        };
        self.taken_after.is_none_or(|after| taken >= after)
            && self.taken_before.is_none_or(|before| taken <= before)
            && self.taken_until.is_none_or(|until| taken < until)
            && added_in
            && updated_in
    }

    pub fn added_bounds(&self) -> (Option<DateTime<Utc>>, Option<DateTime<Utc>>) {
        let (low, high) = self.added_between.unzip();
        (
            [self.added_after, low].into_iter().flatten().max(),
            [self.added_before, high].into_iter().flatten().min(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    FileName,
    Description,
    Path,
    Ocr,
}

impl TextField {
    pub fn immich_field(self) -> &'static str {
        match self {
            Self::FileName => "originalFileName",
            Self::Description => "description",
            Self::Path => "originalPath",
            Self::Ocr => "ocr",
        }
    }

    pub fn immich_text(self, text: &str) -> String {
        match self {
            Self::Ocr => text.to_owned(),
            Self::FileName | Self::Description | Self::Path => literal(text),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<Option<String>>")]
pub enum ExifMatch {
    #[default]
    Any,
    Unknown,
    In(Vec<String>),
}

impl TryFrom<Vec<Option<String>>> for ExifMatch {
    type Error = &'static str;

    fn try_from(values: Vec<Option<String>>) -> Result<Self, Self::Error> {
        match values.as_slice() {
            [] => Ok(Self::Any),
            [None] => Ok(Self::Unknown),
            _ => values
                .into_iter()
                .collect::<Option<Vec<String>>>()
                .map(Self::In)
                .ok_or("an unknown value cannot be combined with other values"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Album(Uuid),
    Person(Uuid),
    Tag(Uuid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaKind {
    Photos,
    Videos,
}

impl MediaKind {
    pub fn immich_type(self) -> &'static str {
        match self {
            Self::Photos => "IMAGE",
            Self::Videos => "VIDEO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Visibility {
    Timeline,
    Archive,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RatingMatch {
    Eq(i8),
    Gte(i8),
    Lte(i8),
    Unrated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rejected {
    Hide,
    Only,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Label {
    None,
    Red,
    Yellow,
    Green,
    Blue,
    Purple,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn picked_ids_read_as_id_sets() {
        let album = Uuid::new_v4();
        let person = Uuid::new_v4();
        let tag = Uuid::new_v4();
        let read = serde_json::from_value::<BrowseFilter>(json!({
            "albums": { "all": [album] },
            "people": { "none": [person] },
            "tags": { "any": [tag] }
        }))
        .ok()
        .map(|filter| (filter.albums, filter.people, filter.tags));
        let expected = (
            IdSet {
                all: vec![album],
                ..IdSet::default()
            },
            IdSet {
                none: vec![person],
                ..IdSet::default()
            },
            IdSet {
                any: vec![tag],
                ..IdSet::default()
            },
        );
        if read != Some(expected) {
            panic!("ids read as {read:?}");
        }
    }

    #[test]
    fn exif_values_read_unknown_only_on_its_own() {
        let cases = [
            (json!([]), Some(ExifMatch::Any)),
            (json!([null]), Some(ExifMatch::Unknown)),
            (
                json!(["SONY", "Canon"]),
                Some(ExifMatch::In(vec!["SONY".into(), "Canon".into()])),
            ),
            (json!([null, "SONY"]), None),
        ];
        for (raw, expected) in cases {
            let read = serde_json::from_value::<BrowseFilter>(json!({ "make": raw.clone() }))
                .ok()
                .map(|filter| filter.make);
            if read != expected {
                panic!("make {raw} read as {read:?}");
            }
        }
    }

    #[test]
    fn media_reads_as_an_immich_asset_type() {
        let cases = [
            (json!({}), Some(None)),
            (json!({ "media": "photos" }), Some(Some("IMAGE"))),
            (json!({ "media": "videos" }), Some(Some("VIDEO"))),
            (json!({ "media": "audio" }), None),
            (json!({ "imagesOnly": true }), None),
        ];
        for (raw, expected) in cases {
            let read = serde_json::from_value::<BrowseFilter>(raw.clone())
                .ok()
                .map(|filter| filter.media.map(MediaKind::immich_type));
            if read != expected {
                panic!("{raw} read as {read:?}");
            }
        }
    }
}
