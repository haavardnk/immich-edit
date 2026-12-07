use kamadak_exif::{In, Tag, Value};

use super::*;

fn ids(tags: &Tags) -> Vec<u16> {
    tags.fields().map(|field| field.tag.number()).collect()
}

fn ifd_entry(tag: u16, format: u16, count: u32, value: [u8; 4]) -> Vec<u8> {
    [
        tag.to_le_bytes().as_slice(),
        &format.to_le_bytes(),
        &count.to_le_bytes(),
        &value,
    ]
    .concat()
}

fn make_entry() -> Vec<u8> {
    ifd_entry(0x010f, 2, 2, *b"X\0\0\0")
}

#[test]
fn parse_keeps_the_ifd_around_one_malformed_tag() {
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &2u16.to_le_bytes(),
        &make_entry(),
        &ifd_entry(0x8769, 4, 1, 38u32.to_le_bytes()),
        &[0; 4],
        &2u16.to_le_bytes(),
        &ifd_entry(0x829a, 5, 1, 0xffffu32.to_le_bytes()),
        &ifd_entry(0xa301, 1, 1, [1, 0, 0, 0]),
        &[0; 4],
    ]
    .concat();
    let Some(tags) = Tags::parse(&tiff) else {
        panic!("one bad entry discarded the whole EXIF block");
    };
    let found = ids(&tags);
    if !found.contains(&0x010f) || !found.contains(&0xa301) || found.contains(&0x829a) {
        panic!("expected Make and SceneType without ExposureTime, got {found:04x?}");
    }
}

#[test]
fn parse_keeps_the_entries_before_a_truncated_ifd() {
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &3u16.to_le_bytes(),
        &make_entry(),
        &ifd_entry(0x0112, 3, 1, [6, 0, 0, 0]),
    ]
    .concat();
    let found = Tags::parse(&tiff)
        .map(|tags| ids(&tags))
        .unwrap_or_default();
    if found != [0x010f, 0x0112] {
        panic!("expected Make and Orientation, got {found:04x?}");
    }
}

#[test]
fn parse_drops_the_nul_padding_after_a_string() {
    let data_at = 8u32 + 2 + 12 + 4;
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &1u16.to_le_bytes(),
        &ifd_entry(0x010f, 2, 32, data_at.to_le_bytes()),
        &[0; 4],
        b"DJI\0",
        &[0; 28],
    ]
    .concat();
    let tags = Tags::parse(&tiff).expect("a padded Make discarded the EXIF block");
    let make = tags.get(Tag::Make).map(|field| &field.value);
    assert!(matches!(make, Some(Value::Ascii(strings)) if strings == &[b"DJI".to_vec()]));
}

#[test]
fn parse_keeps_a_tag_stored_with_an_off_spec_type() {
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &1u16.to_le_bytes(),
        &ifd_entry(0x010f, 7, 4, *b"SONY"),
        &[0; 4],
    ]
    .concat();
    let tags = Tags::parse(&tiff).expect("an off-spec type discarded the EXIF block");
    assert_eq!(tags.get(Tag::Make).and_then(text).as_deref(), Some("SONY"));
}

#[test]
fn parse_reads_a_sub_ifd_pointer_that_claims_a_huge_count() {
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &2u16.to_le_bytes(),
        &make_entry(),
        &ifd_entry(0x8769, 4, 0x3f00_0000, 38u32.to_le_bytes()),
        &[0; 4],
        &1u16.to_le_bytes(),
        &ifd_entry(0xa301, 1, 1, [1, 0, 0, 0]),
        &[0; 4],
    ]
    .concat();
    let found = Tags::parse(&tiff)
        .map(|tags| ids(&tags))
        .unwrap_or_default();
    if found != [0x010f, 0xa301] {
        panic!("expected Make and SceneType past a bad pointer count, got {found:04x?}");
    }
}

#[test]
fn parse_ignores_strip_data_with_a_huge_byte_count() {
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &3u16.to_le_bytes(),
        &make_entry(),
        &ifd_entry(0x0111, 4, 1, 8u32.to_le_bytes()),
        &ifd_entry(0x0117, 4, 1, 0xfc68_0275u32.to_le_bytes()),
        &[0; 4],
    ]
    .concat();
    let found = Tags::parse(&tiff)
        .map(|tags| ids(&tags))
        .unwrap_or_default();
    if !found.contains(&0x010f) {
        panic!("a huge strip byte count discarded the whole EXIF block");
    }
}

#[test]
fn parse_reads_a_capped_ifd_chain() {
    const CHAINED: u32 = 16;
    const IFD_BYTES: u32 = 2 + 12 + 4;
    let chain = (0..CHAINED).flat_map(|index| {
        let next = if index + 1 == CHAINED {
            0
        } else {
            8 + IFD_BYTES * (index + 1)
        };
        [
            1u16.to_le_bytes().to_vec(),
            make_entry(),
            next.to_le_bytes().to_vec(),
        ]
        .concat()
    });
    let tiff: Vec<u8> = b"II\x2a\x00\x08\x00\x00\x00"
        .iter()
        .copied()
        .chain(chain)
        .collect();
    let tags = Tags::parse(&tiff).expect("a long IFD chain discarded the EXIF block");
    if tags.get(Tag::Make).is_none() {
        panic!("expected IFD0's Make, got {:04x?}", ids(&tags));
    }
}

#[test]
fn parse_stops_reading_values_past_its_byte_budget() {
    const SHARED: u32 = MAX_TAG_BYTES as u32;
    const ENTRIES: u16 = 4097;
    let data_at = 8 + 2 + 12 * u32::from(ENTRIES) + 4;
    let entries =
        (0..ENTRIES).flat_map(|i| ifd_entry(0xe000 + i, 7, SHARED, data_at.to_le_bytes()));
    let tiff: Vec<u8> = b"II\x2a\x00\x08\x00\x00\x00"
        .iter()
        .copied()
        .chain(ENTRIES.to_le_bytes())
        .chain(entries)
        .chain([0; 4])
        .chain([0; SHARED as usize])
        .collect();
    let found = Tags::parse(&tiff)
        .map(|tags| ids(&tags))
        .unwrap_or_default();
    let last = 0xe000 + ENTRIES - 1;
    if found.len() != usize::from(ENTRIES) - 1 || found.contains(&last) {
        panic!(
            "expected every entry but the last one, got {} entries",
            found.len()
        );
    }
}

#[test]
fn parse_drops_values_over_the_tag_limit() {
    let data_at = 8u32 + 2 + 12 * 2 + 4;
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &2u16.to_le_bytes(),
        &make_entry(),
        &ifd_entry(0x927c, 7, MAX_TAG_BYTES as u32 + 1, data_at.to_le_bytes()),
        &[0; 4],
        &vec![0; MAX_TAG_BYTES + 1],
    ]
    .concat();
    let found = Tags::parse(&tiff)
        .map(|tags| ids(&tags))
        .unwrap_or_default();
    if found != [0x010f] {
        panic!("expected Make without the oversized MakerNote, got {found:04x?}");
    }
}

#[test]
fn parse_settles_when_a_sub_ifd_overlaps_its_parent() {
    let tiff: [u8; 103] = [
        0x49, 0x49, 0x2a, 0x00, 0x08, 0x00, 0x00, 0x00, 0x12, 0x00, 0xfe, 0x00, 0x04, 0x00, 0x01,
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x03, 0x01, 0x03, 0x00, 0x01, 0x00, 0x00, 0x00,
        0xe6, 0x00, 0x00, 0x00, 0x0f, 0x01, 0x02, 0x00, 0x02, 0x00, 0x00, 0x00, 0x06, 0x01, 0x00,
        0x00, 0x01, 0x01, 0x03, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x4a, 0x01,
        0x04, 0x00, 0x01, 0x00, 0x00, 0x00, 0xa6, 0x33, 0x0b, 0x00, 0x13, 0x02, 0x03, 0x00, 0x01,
        0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x69, 0x87, 0x4a, 0x92, 0x24, 0x49, 0x92, 0x24,
        0x49, 0x00, 0x00, 0x00, 0x01, 0x61, 0xd7, 0x2c, 0x01, 0x61, 0x4f, 0x3c, 0xff,
    ];
    if Tags::parse(&tiff).is_none() {
        panic!("an overlapping sub-IFD discarded the whole EXIF block");
    }
}

#[test]
fn parse_keeps_sub_ifd_data_that_follows_its_entries() {
    let degrees = [6000u32, 100, 30, 1, 0, 1];
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &1u16.to_le_bytes(),
        &ifd_entry(0x8825, 4, 1, 26u32.to_le_bytes()),
        &[0; 4],
        &1u16.to_le_bytes(),
        &ifd_entry(0x0002, 5, 3, 40u32.to_le_bytes()),
        &degrees.map(u32::to_le_bytes).concat(),
    ]
    .concat();
    let latitude = Tags::parse(&tiff).and_then(|tags| tags.get(Tag::GPSLatitude).and_then(number));
    if latitude != Some((6000.0, 100.0)) {
        panic!(
            "expected a 6000/100 degree latitude (found one: {})",
            latitude.is_some()
        );
    }
}

#[test]
fn parse_drops_a_pointer_into_the_header() {
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &2u16.to_le_bytes(),
        &make_entry(),
        &ifd_entry(0x8825, 4, 1, 0u32.to_le_bytes()),
        &[0; 4],
    ]
    .concat();
    let found = Tags::parse(&tiff)
        .map(|tags| ids(&tags))
        .unwrap_or_default();
    if found != [0x010f] {
        panic!("expected Make alone, got {found:04x?}");
    }
}

#[test]
fn parse_refuses_a_flood_of_sub_ifds() {
    const POINTERS: u32 = 2000;
    const REGION: usize = 40_000;
    let region_at = 8 + 2 + 12 * POINTERS + 4;
    let pointers =
        (0..POINTERS).flat_map(|i| ifd_entry(0x8769, 4, 1, (region_at + 2 * i).to_le_bytes()));
    let tiff: Vec<u8> = b"II\x2a\x00\x08\x00\x00\x00"
        .iter()
        .copied()
        .chain((POINTERS as u16).to_le_bytes())
        .chain(pointers)
        .chain([0; 4])
        .chain([0xff; REGION])
        .collect();
    assert!(Tags::parse(&tiff).is_none());
}

#[test]
fn parse_bounds_nul_strings_by_their_segments() {
    const ENTRIES: u16 = 400;
    const LEN: u32 = MAX_TAG_BYTES as u32;
    let data_at = 8 + 2 + 12 * u32::from(ENTRIES) + 4;
    let entries = (0..ENTRIES).flat_map(|i| ifd_entry(0xe000 + i, 2, LEN, data_at.to_le_bytes()));
    let tiff: Vec<u8> = b"II\x2a\x00\x08\x00\x00\x00"
        .iter()
        .copied()
        .chain(ENTRIES.to_le_bytes())
        .chain(entries)
        .chain([0; 4])
        .chain([0; LEN as usize])
        .collect();
    let found = Tags::parse(&tiff)
        .map(|tags| ids(&tags))
        .unwrap_or_default();
    let cost = MAX_TAG_BYTES * (1 + layout::SEGMENT_BYTES);
    assert_eq!(found.len(), layout::MAX_READ_BYTES / cost);
}

#[test]
fn parse_follows_ifd_typed_and_big_endian_short_pointers() {
    let tiff = [
        b"II\x2a\x00\x08\x00\x00\x00".as_slice(),
        &1u16.to_le_bytes(),
        &ifd_entry(0x8769, 13, 1, 26u32.to_le_bytes()),
        &[0; 4],
        &1u16.to_le_bytes(),
        &ifd_entry(0xa301, 1, 1, [1, 0, 0, 0]),
        &[0; 4],
    ]
    .concat();
    let found = Tags::parse(&tiff)
        .map(|tags| ids(&tags))
        .unwrap_or_default();
    assert_eq!(found, [0xa301]);
    let big_endian = [
        b"MM\x00\x2a\x00\x00\x00\x08".as_slice(),
        &1u16.to_be_bytes(),
        &0x8825u16.to_be_bytes(),
        &3u16.to_be_bytes(),
        &1u32.to_be_bytes(),
        &26u16.to_be_bytes(),
        &[0; 2],
        &[0; 4],
        &1u16.to_be_bytes(),
        &1u16.to_be_bytes(),
        &2u16.to_be_bytes(),
        &2u32.to_be_bytes(),
        b"N\0\0\0",
        &[0; 4],
    ]
    .concat();
    let gps =
        Tags::parse(&big_endian).and_then(|tags| tags.get(Tag::GPSLatitudeRef).and_then(text));
    assert_eq!(gps.as_deref(), Some("N"));
}

#[test]
fn text_skips_leading_nuls() {
    let field = Field {
        tag: Tag::Make,
        ifd_num: In::PRIMARY,
        value: Value::Ascii(vec![Vec::new(), b"Canon".to_vec()]),
    };
    assert_eq!(text(&field).as_deref(), Some("Canon"));
}

#[test]
fn set_replaces_by_tag_and_ifd_and_merge_only_fills_gaps() {
    let thumbnail = Field {
        tag: Tag::Make,
        ifd_num: In::THUMBNAIL,
        value: Value::Ascii(vec![b"thumb".to_vec()]),
    };
    let mut tags: Tags = [ascii(Tag::Make, "old"), thumbnail].into_iter().collect();
    tags.set(ascii(Tag::Make, "SONY"));
    assert_eq!(tags.fields().count(), 2);
    let fallback: Tags = [ascii(Tag::Make, "raw"), ascii(Tag::Model, "ILCE-7M4")]
        .into_iter()
        .collect();
    let merged = Tags::merge(Some(tags), Some(fallback)).unwrap();
    assert_eq!(
        merged.get(Tag::Make).and_then(text).as_deref(),
        Some("SONY")
    );
    assert_eq!(
        merged.get(Tag::Model).and_then(text).as_deref(),
        Some("ILCE-7M4")
    );
}
