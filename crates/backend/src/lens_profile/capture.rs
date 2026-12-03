use lens_profiles::Capture;
use little_exif::exif_tag::ExifTag;
use little_exif::metadata::Metadata;
use raw_pipeline::frame::RawFrame;

use crate::immich::dto::ExifInfo;

const EXIF_INFINITE_DISTANCE: u32 = u32::MAX;

pub fn capture(exif: Option<&ExifInfo>, raw: Option<&Metadata>) -> Capture {
    let raw_text = |tag: ExifTag| raw.and_then(|meta| text_tag(meta, &tag));
    let raw_number = |tag: ExifTag| raw.and_then(|meta| number_tag(meta, &tag));
    Capture {
        make: exif
            .and_then(|exif| text(exif.make.as_deref()?))
            .or_else(|| raw_text(ExifTag::Make(String::new()))),
        model: exif
            .and_then(|exif| text(exif.model.as_deref()?))
            .or_else(|| raw_text(ExifTag::Model(String::new()))),
        lens: exif.and_then(|exif| text(exif.lens_model.as_deref()?)),
        raw_lens: raw_text(ExifTag::LensModel(String::new())),
        focal: exif
            .and_then(|exif| positive(exif.focal_length?))
            .or_else(|| raw_number(ExifTag::FocalLength(Vec::new()))),
        focal_35: raw_number(ExifTag::FocalLengthIn35mmFormat(Vec::new())),
        aperture: exif
            .and_then(|exif| positive(exif.f_number?))
            .or_else(|| raw_number(ExifTag::FNumber(Vec::new()))),
        distance: raw_number(ExifTag::SubjectDistance(Vec::new())),
    }
}

pub fn raw_metadata(frame: &RawFrame) -> Option<&Metadata> {
    frame.exif.as_ref().filter(|_| frame.meta.is_raw)
}

fn text(value: &str) -> Option<String> {
    let value = value.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    (!value.is_empty()).then(|| value.to_string())
}

fn positive(value: f64) -> Option<f32> {
    let value = value as f32;
    (value.is_finite() && value > 0.0).then_some(value)
}

fn text_tag(meta: &Metadata, tag: &ExifTag) -> Option<String> {
    match meta.get_tag(tag).next()? {
        ExifTag::Make(value) | ExifTag::Model(value) | ExifTag::LensModel(value) => text(value),
        _ => None,
    }
}

fn number_tag(meta: &Metadata, tag: &ExifTag) -> Option<f32> {
    let value = match meta.get_tag(tag).next()? {
        ExifTag::FocalLength(values)
        | ExifTag::FNumber(values)
        | ExifTag::SubjectDistance(values) => {
            let value = values.first()?;
            if value.denominator == 0 || value.nominator == EXIF_INFINITE_DISTANCE {
                return None;
            }
            f64::from(value.nominator) / f64::from(value.denominator)
        }
        ExifTag::FocalLengthIn35mmFormat(values) => f64::from(*values.first()?),
        _ => return None,
    };
    positive(value)
}

#[cfg(test)]
mod tests {
    use little_exif::rational::uR64;

    use super::*;

    fn rational(nominator: u32, denominator: u32) -> Vec<uR64> {
        vec![uR64 {
            nominator,
            denominator,
        }]
    }

    fn raw(tags: Vec<ExifTag>) -> Metadata {
        let mut meta = Metadata::new();
        tags.into_iter().for_each(|tag| meta.set_tag(tag));
        meta
    }

    #[test]
    fn raw_tags_fill_what_immich_lacks() {
        let exif: ExifInfo = serde_json::from_value(serde_json::json!({
            "make": "SONY",
            "model": "ILCE-7M4",
            "lensModel": "Unknown (0)",
            "fNumber": 2.8,
        }))
        .unwrap();
        let meta = raw(vec![
            ExifTag::Make("Ignored".into()),
            ExifTag::LensModel("E 70-180mm F2.8 A056\0".into()),
            ExifTag::FocalLength(rational(1050, 10)),
            ExifTag::FocalLengthIn35mmFormat(vec![157]),
            ExifTag::FNumber(rational(40, 10)),
            ExifTag::SubjectDistance(rational(3, 1)),
        ]);
        let read = capture(Some(&exif), Some(&meta));
        assert_eq!(read.make.as_deref(), Some("SONY"));
        assert_eq!(read.lens.as_deref(), Some("Unknown (0)"));
        assert_eq!(read.raw_lens.as_deref(), Some("E 70-180mm F2.8 A056"));
        assert_eq!(read.focal, Some(105.0));
        assert_eq!(read.focal_35, Some(157.0));
        assert_eq!(read.aperture, Some(2.8));
        assert_eq!(read.distance, Some(3.0));
    }

    #[test]
    fn unknown_distances_and_empty_names_are_dropped() {
        let meta = raw(vec![
            ExifTag::LensModel(" \0".into()),
            ExifTag::SubjectDistance(rational(EXIF_INFINITE_DISTANCE, 1)),
            ExifTag::FocalLengthIn35mmFormat(vec![0]),
        ]);
        let read = capture(None, Some(&meta));
        assert_eq!(read, Capture::default());
        let zero = raw(vec![ExifTag::SubjectDistance(rational(0, 1))]);
        assert_eq!(capture(None, Some(&zero)).distance, None);
    }
}
