use kamadak_exif::{Context, Field, In, Rational, Tag, Value};
use raw_pipeline::metadata::Tags;

pub fn tags(fields: impl IntoIterator<Item = (Tag, Value)>) -> Tags {
    fields
        .into_iter()
        .map(|(tag, value)| Field {
            tag,
            ifd_num: In::PRIMARY,
            value,
        })
        .collect()
}

pub fn ascii(text: &str) -> Value {
    Value::Ascii(vec![text.as_bytes().to_vec()])
}

pub fn rationals(values: &[(u32, u32)]) -> Value {
    Value::Rational(values.iter().map(|&v| Rational::from(v)).collect())
}

pub fn camera_with_gps() -> Tags {
    tags([
        (Tag::Make, ascii("SONY")),
        (Tag::GPSLatitudeRef, ascii("N")),
        (Tag::GPSLatitude, rationals(&[(59, 1); 3])),
    ])
}

pub fn text(tags: &Tags, id: u16) -> Option<String> {
    tags.primary()
        .find(|field| field.tag.number() == id)
        .and_then(|field| match &field.value {
            Value::Ascii(strings) => strings.first(),
            _ => None,
        })
        .map(|bytes| {
            String::from_utf8_lossy(bytes)
                .trim_end_matches('\0')
                .to_string()
        })
}

pub fn has_gps(tags: &Tags) -> bool {
    tags.fields()
        .any(|field| field.tag.context() == Context::Gps)
}
