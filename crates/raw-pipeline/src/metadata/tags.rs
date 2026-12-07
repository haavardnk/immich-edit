mod field;
mod layout;
mod value;

use std::io::Cursor;

use kamadak_exif::experimental::Writer;
use kamadak_exif::{Error, Field, In, Reader, Tag, Value};

pub(crate) use field::{ascii, byte, long, rationals, short, signed, undefined};
use value::unpadded;
pub(crate) use value::{encoded, number, text, uint};

pub(crate) const MAX_TAG_BYTES: usize = 4096;

#[derive(Debug, Clone, Default)]
pub struct Tags {
    fields: Vec<Field>,
}

impl Tags {
    pub fn parse(tiff: &[u8]) -> Option<Tags> {
        let layout = layout::scan(tiff)?;
        let exif = match Reader::new().continue_on_error(true).read_raw(layout.tiff) {
            Ok(exif) => exif,
            Err(Error::PartialResult(partial)) => partial.into_inner().0,
            Err(_) => return None,
        };
        let tags: Tags = layout
            .readable
            .into_iter()
            .filter_map(|(tag, ifd)| exif.get_field(tag, ifd))
            .filter(|field| !matches!(field.value, Value::Unknown(..)))
            .map(unpadded)
            .collect();
        (!tags.fields.is_empty()).then_some(tags)
    }

    pub fn fields(&self) -> impl Iterator<Item = &Field> {
        self.fields.iter()
    }

    pub fn primary(&self) -> impl Iterator<Item = &Field> {
        self.fields
            .iter()
            .filter(|field| field.ifd_num == In::PRIMARY)
    }

    pub fn get(&self, tag: Tag) -> Option<&Field> {
        self.primary().find(|field| field.tag == tag)
    }

    pub(crate) fn set(&mut self, field: Field) {
        match self.position(&field) {
            Some(index) => self.fields[index] = field,
            None => self.fields.push(field),
        }
    }

    pub fn merge(primary: Option<Tags>, fallback: Option<Tags>) -> Option<Tags> {
        let Some(mut primary) = primary else {
            return fallback;
        };
        for field in fallback.into_iter().flat_map(|tags| tags.fields) {
            if primary.position(&field).is_none() {
                primary.fields.push(field);
            }
        }
        Some(primary)
    }

    pub(crate) fn encode(&self) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::new();
        self.primary().for_each(|field| writer.push_field(field));
        let mut out = Cursor::new(Vec::new());
        writer.write(&mut out, true)?;
        Ok(out.into_inner())
    }

    fn position(&self, field: &Field) -> Option<usize> {
        self.fields
            .iter()
            .position(|f| f.tag == field.tag && f.ifd_num == field.ifd_num)
    }
}

impl FromIterator<Field> for Tags {
    fn from_iter<I: IntoIterator<Item = Field>>(fields: I) -> Tags {
        let mut tags = Tags::default();
        fields.into_iter().for_each(|field| tags.set(field));
        tags
    }
}

#[cfg(test)]
mod tests;
