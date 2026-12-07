use kamadak_exif::{Field, Tag};

use super::tags::{self, Tags};

const UNKNOWN: f64 = u32::MAX as f64;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shot {
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens_model: Option<String>,
    pub focal_length: Option<f64>,
    pub focal_length_35mm: Option<f64>,
    pub f_number: Option<f64>,
    pub exposure_time: Option<f64>,
    pub iso: Option<f64>,
    pub subject_distance: Option<f64>,
}

impl Shot {
    pub fn read(exif: &Tags) -> Shot {
        let read = |tag: Tag, value: fn(&Field) -> Option<f64>| exif.get(tag).and_then(value);
        let name = |tag: Tag| exif.get(tag).and_then(text);
        Shot {
            make: name(Tag::Make),
            model: name(Tag::Model),
            lens_model: name(Tag::LensModel),
            focal_length: read(Tag::FocalLength, rational),
            focal_length_35mm: read(Tag::FocalLengthIn35mmFilm, whole),
            f_number: read(Tag::FNumber, rational),
            exposure_time: read(Tag::ExposureTime, rational),
            iso: read(Tag::PhotographicSensitivity, whole).or_else(|| read(Tag::ISOSpeed, whole)),
            subject_distance: read(Tag::SubjectDistance, rational),
        }
    }
}

fn text(field: &Field) -> Option<String> {
    let value = tags::text(field)?;
    let value = value.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    (!value.is_empty()).then(|| value.to_string())
}

fn rational(field: &Field) -> Option<f64> {
    let (num, denom) = tags::number(field)?;
    if denom == 0.0 || num == UNKNOWN {
        return None;
    }
    positive(num / denom)
}

fn whole(field: &Field) -> Option<f64> {
    positive(f64::from(tags::uint(field)?))
}

fn positive(value: f64) -> Option<f64> {
    (value.is_finite() && value > 0.0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exif(fields: Vec<Field>) -> Tags {
        fields.into_iter().collect()
    }

    #[test]
    fn a_shot_reads_camera_lens_and_exposure() {
        let shot = Shot::read(&exif(vec![
            tags::ascii(Tag::Make, "SONY"),
            tags::ascii(Tag::LensModel, "E 70-180mm F2.8 A056\0"),
            tags::rationals(Tag::FocalLength, [(1050, 10)]),
            tags::short(Tag::FocalLengthIn35mmFilm, vec![157]),
            tags::rationals(Tag::FNumber, [(40, 10)]),
            tags::rationals(Tag::ExposureTime, [(1, 250)]),
            tags::long(Tag::ISOSpeed, vec![6400]),
            tags::rationals(Tag::SubjectDistance, [(3, 1)]),
        ]));
        assert_eq!(shot.make.as_deref(), Some("SONY"));
        assert_eq!(shot.lens_model.as_deref(), Some("E 70-180mm F2.8 A056"));
        assert_eq!(shot.focal_length, Some(105.0));
        assert_eq!(shot.focal_length_35mm, Some(157.0));
        assert_eq!(shot.f_number, Some(4.0));
        assert_eq!(shot.exposure_time, Some(0.004));
        assert_eq!(shot.iso, Some(6400.0));
        assert_eq!(shot.subject_distance, Some(3.0));
    }

    #[test]
    fn unknown_values_and_empty_names_are_dropped() {
        let shot = Shot::read(&exif(vec![
            tags::ascii(Tag::LensModel, " \0"),
            tags::rationals(Tag::SubjectDistance, [(u32::MAX, 1)]),
            tags::rationals(Tag::FocalLength, [(50, 0)]),
            tags::short(Tag::FocalLengthIn35mmFilm, vec![0]),
            tags::short(Tag::PhotographicSensitivity, vec![0]),
        ]));
        assert_eq!(shot, Shot::default());
        let zero = Shot::read(&exif(vec![tags::rationals(Tag::SubjectDistance, [(0, 1)])]));
        assert_eq!(zero.subject_distance, None);
    }

    #[test]
    fn iso_prefers_photographic_sensitivity_over_iso_speed() {
        let shot = Shot::read(&exif(vec![
            tags::short(Tag::PhotographicSensitivity, vec![200]),
            tags::long(Tag::ISOSpeed, vec![6400]),
        ]));
        assert_eq!(shot.iso, Some(200.0));
    }
}
