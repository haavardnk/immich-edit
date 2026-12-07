use lens_profiles::Capture;
use raw_pipeline::frame::RawFrame;
use raw_pipeline::metadata::Shot;

use crate::immich::dto::ExifInfo;

pub fn capture(exif: Option<&ExifInfo>, raw: Option<&Shot>) -> Capture {
    let raw = raw.cloned().unwrap_or_default();
    Capture {
        make: exif
            .and_then(|exif| text(exif.make.as_deref()?))
            .or(raw.make),
        model: exif
            .and_then(|exif| text(exif.model.as_deref()?))
            .or(raw.model),
        lens: exif.and_then(|exif| text(exif.lens_model.as_deref()?)),
        raw_lens: raw.lens_model,
        focal: exif
            .and_then(|exif| positive(exif.focal_length?))
            .or_else(|| positive(raw.focal_length?)),
        focal_35: raw.focal_length_35mm.and_then(positive),
        aperture: exif
            .and_then(|exif| positive(exif.f_number?))
            .or_else(|| positive(raw.f_number?)),
        distance: raw.subject_distance.and_then(positive),
    }
}

pub fn raw_shot(frame: &RawFrame) -> Option<Shot> {
    frame
        .exif
        .as_ref()
        .filter(|_| frame.meta.is_raw)
        .map(Shot::read)
}

fn text(value: &str) -> Option<String> {
    let value = value.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    (!value.is_empty()).then(|| value.to_string())
}

fn positive(value: f64) -> Option<f32> {
    let value = value as f32;
    (value.is_finite() && value > 0.0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_tags_fill_what_immich_lacks() {
        let exif: ExifInfo = serde_json::from_value(serde_json::json!({
            "make": "SONY",
            "model": "ILCE-7M4",
            "lensModel": "Unknown (0)",
            "fNumber": 2.8,
        }))
        .unwrap();
        let shot = Shot {
            make: Some("Ignored".into()),
            lens_model: Some("E 70-180mm F2.8 A056".into()),
            focal_length: Some(105.0),
            focal_length_35mm: Some(157.0),
            f_number: Some(4.0),
            subject_distance: Some(3.0),
            ..Shot::default()
        };
        let read = capture(Some(&exif), Some(&shot));
        assert_eq!(read.make.as_deref(), Some("SONY"));
        assert_eq!(read.lens.as_deref(), Some("Unknown (0)"));
        assert_eq!(read.raw_lens.as_deref(), Some("E 70-180mm F2.8 A056"));
        assert_eq!(read.focal, Some(105.0));
        assert_eq!(read.focal_35, Some(157.0));
        assert_eq!(read.aperture, Some(2.8));
        assert_eq!(read.distance, Some(3.0));
    }

    #[test]
    fn nothing_known_reads_as_an_empty_capture() {
        assert_eq!(capture(None, None), Capture::default());
        assert_eq!(capture(None, Some(&Shot::default())), Capture::default());
    }
}
