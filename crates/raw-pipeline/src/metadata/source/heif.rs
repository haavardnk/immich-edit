use std::panic::catch_unwind;

use heifer::HeifFile;

use crate::metadata::Tags;

pub(super) fn read(data: &[u8]) -> Option<Tags> {
    let exif = catch_unwind(|| {
        let file = HeifFile::parse(data).ok()?;
        file.exif(file.primary_id).ok()?
    });
    Tags::parse(&exif.ok()??)
}
