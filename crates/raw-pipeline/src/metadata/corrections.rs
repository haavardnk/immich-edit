use kamadak_exif::{Field, Tag};

use super::tags;

const ARC_MILLIS: u64 = 1000;
const MAX_TEXT_BYTES: usize = 2000;
const TIME_TAGS: [u16; 6] = [0x9003, 0x9004, 0x9011, 0x9012, 0x9291, 0x9292];
const DESCRIPTION_TAG: u16 = 0x010e;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Corrections {
    pub taken: Option<Taken>,
    pub location: Location,
    pub description: Description,
    pub credit: Credit,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Credit {
    pub creator: Option<String>,
    pub copyright: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taken {
    pub wall: WallTime,
    pub millis: u32,
    pub offset_minutes: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Location {
    #[default]
    Keep,
    Set {
        latitude: f64,
        longitude: f64,
    },
    Remove,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Description {
    #[default]
    Keep,
    Set(String),
    Clear,
}

impl Corrections {
    pub(crate) fn rewrites(&self) -> bool {
        !self.overrides().is_empty() || !self.credit.tags().is_empty()
    }

    pub(crate) fn removes_location(&self) -> bool {
        self.location == Location::Remove
    }

    pub(crate) fn overrides(&self) -> Vec<Field> {
        let taken = self.taken.iter().flat_map(Taken::tags);
        let location = match self.location {
            Location::Set {
                latitude,
                longitude,
            } => gps_tags(latitude, longitude),
            Location::Keep | Location::Remove => Vec::new(),
        };
        let description = match &self.description {
            Description::Set(text) => vec![tags::ascii(Tag::ImageDescription, capped(text))],
            Description::Keep | Description::Clear => Vec::new(),
        };
        taken.chain(location).chain(description).collect()
    }

    pub(crate) fn cleared(&self) -> Vec<u16> {
        let taken = self.taken.iter().flat_map(|_| TIME_TAGS);
        let description = (self.description == Description::Clear).then_some(DESCRIPTION_TAG);
        taken.chain(description).collect()
    }
}

impl Credit {
    pub(crate) fn tags(&self) -> Vec<Field> {
        [
            (Tag::Artist, &self.creator),
            (Tag::Copyright, &self.copyright),
        ]
        .into_iter()
        .filter_map(|(tag, text)| Some(tags::ascii(tag, capped(text.as_deref()?))))
        .collect()
    }
}

impl Taken {
    fn tags(&self) -> Vec<Field> {
        let wall = &self.wall;
        let stamp = format!(
            "{:04}:{:02}:{:02} {:02}:{:02}:{:02}",
            wall.year, wall.month, wall.day, wall.hour, wall.minute, wall.second
        );
        let millis = format!("{:03}", self.millis);
        let offsets = self.offset_minutes.map(offset_text).map(|text| {
            [Tag::OffsetTimeOriginal, Tag::OffsetTimeDigitized].map(|tag| tags::ascii(tag, &text))
        });
        [
            tags::ascii(Tag::DateTimeOriginal, &stamp),
            tags::ascii(Tag::DateTimeDigitized, &stamp),
            tags::ascii(Tag::SubSecTimeOriginal, &millis),
            tags::ascii(Tag::SubSecTimeDigitized, &millis),
        ]
        .into_iter()
        .chain(offsets.into_iter().flatten())
        .collect()
    }
}

fn offset_text(minutes: i64) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let total = minutes.abs();
    format!("{sign}{:02}:{:02}", total / 60, total % 60)
}

fn gps_tags(latitude: f64, longitude: f64) -> Vec<Field> {
    let valid = latitude.is_finite()
        && longitude.is_finite()
        && latitude.abs() <= 90.0
        && longitude.abs() <= 180.0;
    if !valid {
        return Vec::new();
    }
    vec![
        tags::ascii(Tag::GPSLatitudeRef, if latitude < 0.0 { "S" } else { "N" }),
        tags::rationals(Tag::GPSLatitude, dms(latitude)),
        tags::ascii(
            Tag::GPSLongitudeRef,
            if longitude < 0.0 { "W" } else { "E" },
        ),
        tags::rationals(Tag::GPSLongitude, dms(longitude)),
    ]
}

fn dms(value: f64) -> [(u32, u32); 3] {
    let total = (value.abs() * 3600.0 * ARC_MILLIS as f64).round() as u64;
    let per_degree = 3600 * ARC_MILLIS;
    let per_minute = 60 * ARC_MILLIS;
    [
        ((total / per_degree) as u32, 1),
        (((total % per_degree) / per_minute) as u32, 1),
        ((total % per_minute) as u32, ARC_MILLIS as u32),
    ]
}

fn capped(text: &str) -> &str {
    if text.len() <= MAX_TEXT_BYTES {
        return text;
    }
    let end = (0..=MAX_TEXT_BYTES)
        .rev()
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(0);
    &text[..end]
}

#[cfg(test)]
mod tests;
