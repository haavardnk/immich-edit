use little_exif::exif_tag::ExifTag;
use little_exif::metadata::Metadata;

const UNKNOWN: u32 = u32::MAX;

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
    pub fn read(exif: &Metadata) -> Shot {
        let tag = |probe: ExifTag| exif.get_tag(&probe).next();
        Shot {
            make: tag(ExifTag::Make(String::new())).and_then(text),
            model: tag(ExifTag::Model(String::new())).and_then(text),
            lens_model: tag(ExifTag::LensModel(String::new())).and_then(text),
            focal_length: tag(ExifTag::FocalLength(Vec::new())).and_then(rational),
            focal_length_35mm: tag(ExifTag::FocalLengthIn35mmFormat(Vec::new())).and_then(whole),
            f_number: tag(ExifTag::FNumber(Vec::new())).and_then(rational),
            exposure_time: tag(ExifTag::ExposureTime(Vec::new())).and_then(rational),
            iso: tag(ExifTag::ISO(Vec::new()))
                .and_then(whole)
                .or_else(|| tag(ExifTag::ISOSpeed(Vec::new())).and_then(whole)),
            subject_distance: tag(ExifTag::SubjectDistance(Vec::new())).and_then(rational),
        }
    }
}

fn text(tag: &ExifTag) -> Option<String> {
    let (ExifTag::Make(value) | ExifTag::Model(value) | ExifTag::LensModel(value)) = tag else {
        return None;
    };
    let value = value.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    (!value.is_empty()).then(|| value.to_string())
}

fn rational(tag: &ExifTag) -> Option<f64> {
    let (ExifTag::FocalLength(values)
    | ExifTag::FNumber(values)
    | ExifTag::ExposureTime(values)
    | ExifTag::SubjectDistance(values)) = tag
    else {
        return None;
    };
    let value = values.first()?;
    if value.denominator == 0 || value.nominator == UNKNOWN {
        return None;
    }
    positive(f64::from(value.nominator) / f64::from(value.denominator))
}

fn whole(tag: &ExifTag) -> Option<f64> {
    let value = match tag {
        ExifTag::FocalLengthIn35mmFormat(values) | ExifTag::ISO(values) => {
            f64::from(*values.first()?)
        }
        ExifTag::ISOSpeed(values) => f64::from(*values.first()?),
        _ => return None,
    };
    positive(value)
}

fn positive(value: f64) -> Option<f64> {
    (value.is_finite() && value > 0.0).then_some(value)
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

    fn exif(tags: Vec<ExifTag>) -> Metadata {
        let mut meta = Metadata::new();
        tags.into_iter().for_each(|tag| meta.set_tag(tag));
        meta
    }

    #[test]
    fn a_shot_reads_camera_lens_and_exposure() {
        let shot = Shot::read(&exif(vec![
            ExifTag::Make("SONY".into()),
            ExifTag::LensModel("E 70-180mm F2.8 A056\0".into()),
            ExifTag::FocalLength(rational(1050, 10)),
            ExifTag::FocalLengthIn35mmFormat(vec![157]),
            ExifTag::FNumber(rational(40, 10)),
            ExifTag::ExposureTime(rational(1, 250)),
            ExifTag::ISOSpeed(vec![6400]),
            ExifTag::SubjectDistance(rational(3, 1)),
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
            ExifTag::LensModel(" \0".into()),
            ExifTag::SubjectDistance(rational(UNKNOWN, 1)),
            ExifTag::FocalLength(rational(50, 0)),
            ExifTag::FocalLengthIn35mmFormat(vec![0]),
            ExifTag::ISO(vec![0]),
        ]));
        assert_eq!(shot, Shot::default());
        let zero = Shot::read(&exif(vec![ExifTag::SubjectDistance(rational(0, 1))]));
        assert_eq!(zero.subject_distance, None);
    }

    #[test]
    fn iso_prefers_the_iso_tag_over_iso_speed() {
        let shot = Shot::read(&exif(vec![
            ExifTag::ISO(vec![200]),
            ExifTag::ISOSpeed(vec![6400]),
        ]));
        assert_eq!(shot.iso, Some(200.0));
    }
}
