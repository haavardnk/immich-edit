use kamadak_exif::{Field, Tag, Value};

use super::corrections::capped;
use super::tags::{self, Tags};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Credit {
    pub creator: Option<String>,
    pub copyright: Option<String>,
}

impl Credit {
    pub fn missing_in(&self, exif: &Tags) -> Credit {
        let missing = |tag, text: &Option<String>| {
            let own = exif.get(tag).is_some_and(is_filled);
            text.clone().filter(|_| !own)
        };
        Credit {
            creator: missing(Tag::Artist, &self.creator),
            copyright: missing(Tag::Copyright, &self.copyright),
        }
    }

    pub fn xmp(&self) -> Option<String> {
        let list = |name, kind, item, text: &Option<String>| {
            let text = escaped(text.as_deref()?);
            Some(format!(
                "<dc:{name}><rdf:{kind}><rdf:li{item}>{text}</rdf:li></rdf:{kind}></dc:{name}>"
            ))
        };
        let creator = list("creator", "Seq", "", &self.creator);
        let rights = list("rights", "Alt", r#" xml:lang="x-default""#, &self.copyright);
        let fields: String = [creator, rights].into_iter().flatten().collect();
        (!fields.is_empty()).then(|| {
            format!(
                concat!(
                    r#"<?xml version="1.0" encoding="UTF-8"?>"#,
                    "\n",
                    r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">"#,
                    r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">"#,
                    r#"<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/">"#,
                    "{fields}</rdf:Description></rdf:RDF></x:xmpmeta>\n",
                ),
                fields = fields,
            )
        })
    }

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

fn is_filled(field: &Field) -> bool {
    let Value::Ascii(parts) = &field.value else {
        return true;
    };
    let blank = |byte: &u8| *byte == 0 || byte.is_ascii_whitespace();
    !parts.iter().flatten().all(blank)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credit(creator: Option<&str>, copyright: Option<&str>) -> Credit {
        Credit {
            creator: creator.map(String::from),
            copyright: copyright.map(String::from),
        }
    }

    #[test]
    fn only_what_the_photo_lacks_is_credited() {
        let mut exif = Tags::default();
        exif.set(tags::ascii(Tag::Artist, "Camera"));
        exif.set(tags::ascii(Tag::Copyright, "  "));
        let given = credit(Some("Kari"), Some("(c) Kari"));
        assert_eq!(given.missing_in(&exif), credit(None, Some("(c) Kari")));
        assert_eq!(given.missing_in(&Tags::default()), given);
    }

    #[test]
    fn the_xmp_file_holds_only_the_given_fields() {
        let xmp = credit(Some("Kari & <Ola>"), None).xmp().unwrap();
        assert!(xmp.contains("<rdf:li>Kari &amp; &lt;Ola&gt;</rdf:li>"));
        assert!(!xmp.contains("dc:rights"));
        assert_eq!(Credit::default().xmp(), None);
    }
}
