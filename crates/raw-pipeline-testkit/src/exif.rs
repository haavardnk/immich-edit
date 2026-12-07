use little_exif::endian::Endian;
use little_exif::exif_tag::ExifTag;
use little_exif::ifd::ExifTagGroup;
use little_exif::metadata::Metadata;

pub fn camera_with_gps() -> Metadata {
    let mut meta = Metadata::new();
    meta.set_tag(ExifTag::Make("SONY".into()));
    meta.set_tag(ExifTag::GPSLatitudeRef("N".into()));
    meta.set_tag(ExifTag::GPSLatitude(vec![59u32.into(); 3]));
    meta
}

pub fn text(tags: &Metadata, id: u16) -> Option<String> {
    tags.into_iter()
        .find(|tag| tag.as_u16() == id && tag.is_string())
        .map(|tag| {
            let bytes = tag.value_as_u8_vec(&Endian::Little);
            String::from_utf8_lossy(&bytes)
                .trim_end_matches('\0')
                .to_string()
        })
}

pub fn has_gps(tags: &Metadata) -> bool {
    tags.into_iter()
        .any(|tag| tag.get_group() == ExifTagGroup::GPS)
}
