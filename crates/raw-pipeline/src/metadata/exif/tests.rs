use kamadak_exif::{Context, Field, In, Tag, Value};

use super::*;
use crate::encode::jpeg::EXIF_BUDGET;
use crate::encode::{ImageRgb8, encode_jpeg_rgb};
use crate::frame::{JpegSubsampling, OutputColorSpace};

const COMPOSITE_EXPOSURES: Tag = Tag(Context::Exif, 0xa462);

fn jpeg_with(exif: ExifBlock) -> Vec<u8> {
    let rgb = vec![128u8; 16 * 16 * 3];
    let img = ImageRgb8 {
        rgb: &rgb,
        width: 16,
        height: 16,
    };
    encode_jpeg_rgb(
        img,
        90,
        JpegSubsampling::Chroma420,
        OutputColorSpace::SRgb,
        Some(&exif),
    )
    .unwrap()
}

fn ids(exif: &Tags) -> Vec<u16> {
    exif.fields().map(|field| field.tag.number()).collect()
}

fn sanitized(src: &Tags, location: bool, budget: Option<usize>) -> ExifBlock {
    block(
        src,
        location,
        &Corrections::default(),
        budget,
        true,
        (16, 16),
    )
    .unwrap()
}

fn text(tag: Tag) -> Field {
    tags::ascii(tag, &"x".repeat(4090))
}

fn blob(tag: Tag) -> Field {
    tags::undefined(tag, vec![0x5a; 4090])
}

fn oversized(extra: &[Field]) -> Tags {
    let capture = [
        text(Tag::Make),
        text(Tag::Model),
        text(Tag::LensMake),
        text(Tag::LensModel),
        text(Tag::Artist),
        text(Tag::Copyright),
        blob(Tag::GPSAreaInformation),
        tags::rationals(Tag::GPSLatitude, [(59, 1); 3]),
        blob(Tag::MakerNote),
        blob(Tag::UserComment),
    ];
    let other = [
        text(Tag::ImageDescription),
        text(Tag::Software),
        text(Tag::SpectralSensitivity),
        text(Tag::RelatedSoundFile),
        text(Tag::SubSecTime),
        text(Tag::SubSecTimeDigitized),
        blob(Tag::OECF),
        text(Tag::CameraOwnerName),
        text(Tag::BodySerialNumber),
        text(Tag::LensSerialNumber),
    ];
    let src: Tags = capture
        .into_iter()
        .chain(other)
        .chain(extra.iter().cloned())
        .collect();
    let size = sanitized(&src, true, None).tiff.len();
    if size <= EXIF_BUDGET {
        panic!("fixture fits APP1 without shrinking: {size} bytes");
    }
    src
}

#[test]
fn block_shrinks_exif_to_fit_jpeg_app1() {
    let more = [blob(Tag::CFAPattern), blob(COMPOSITE_EXPOSURES)];
    let cases: [(&[Field], &[u16], &[u16]); 2] = [
        (&[], &[0x010e, 0x0131, 0x010f, 0x0002], &[0x9286]),
        (
            &more,
            &[0x010f, 0x0131, 0x013b, 0x8298, 0x001c, 0x0002],
            &[0x010e, 0xa302],
        ),
    ];
    for (extra, kept, dropped) in cases {
        let exif = sanitized(&oversized(extra), true, Some(EXIF_BUDGET));
        let bytes = jpeg_with(exif);
        if bytes[2..4] != [0xff, 0xe1] {
            panic!("APP1 does not follow SOI");
        }
        let app1 = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
        if bytes[4 + app1] != 0xff {
            panic!("APP1 length does not land on the next marker");
        }
        let found = ids(&crate::metadata::read(&bytes).expect("output has parseable exif"));
        let missing: Vec<&u16> = kept.iter().filter(|id| !found.contains(id)).collect();
        let leaked: Vec<&u16> = dropped.iter().filter(|id| found.contains(id)).collect();
        if !missing.is_empty() || !leaked.is_empty() {
            panic!("missing {missing:04x?}, leaked {leaked:04x?}");
        }
    }
}

#[test]
fn block_without_budget_keeps_every_tag() {
    let exif = sanitized(&oversized(&[]), true, None);
    let found = ids(&Tags::parse(&exif.tiff).expect("block parses"));
    let missing: Vec<&u16> = [0x9286, 0x9290, 0x010e]
        .iter()
        .filter(|id| !found.contains(id))
        .collect();
    if !missing.is_empty() {
        panic!("unbudgeted block lost {missing:04x?}");
    }
}

#[test]
fn block_without_location_keeps_the_camera_and_drops_gps() {
    let src: Tags = [
        tags::ascii(Tag::Make, "SONY"),
        tags::rationals(Tag::GPSLatitude, [(59, 1); 3]),
        tags::ascii(Tag::GPSLatitudeRef, "N"),
    ]
    .into_iter()
    .collect();
    let exif = sanitized(&src, false, None);
    let parsed = Tags::parse(&exif.tiff).expect("block parses");
    let make = parsed.get(Tag::Make).and_then(tags::text);
    if make.as_deref() != Some("SONY") || parsed.fields().any(is_gps) {
        panic!("expected Make without GPS, got {:04x?}", ids(&parsed));
    }
}

#[test]
fn block_keeps_ifd0_values_over_the_thumbnail_ifd() {
    let thumbnail = Field {
        tag: Tag::XResolution,
        ifd_num: In::THUMBNAIL,
        value: Value::Rational(vec![(72, 1).into()]),
    };
    let src: Tags = [tags::rationals(Tag::XResolution, [(300, 1)]), thumbnail]
        .into_iter()
        .collect();
    let exif = sanitized(&src, true, None);
    let parsed = Tags::parse(&exif.tiff).expect("block parses");
    let resolutions: Vec<f64> = parsed
        .fields()
        .filter(|field| field.tag == Tag::XResolution)
        .filter_map(tags::number)
        .map(|(num, denom)| num / denom)
        .collect();
    if resolutions != [300.0] {
        panic!("expected the IFD0 resolution only, got {resolutions:?}");
    }
}

#[test]
fn block_drops_embedded_preview_strips_and_calibration_blobs() {
    let src: Tags = [
        tags::ascii(Tag::Make, "SONY"),
        tags::long(Tag::StripOffsets, vec![512]),
        tags::long(Tag::StripByteCounts, vec![4_000_000]),
        blob(Tag::OECF),
        blob(Tag::DeviceSettingDescription),
    ]
    .into_iter()
    .collect();
    let exif = sanitized(&src, true, None);
    let found = ids(&Tags::parse(&exif.tiff).expect("block parses"));
    let leaked = [0x0111, 0x0117, 0x8828, 0xa40b];
    if !found.contains(&0x010f) || leaked.iter().any(|id| found.contains(id)) {
        panic!("expected Make without strips or calibration blobs, got {found:04x?}");
    }
}

#[test]
fn block_copies_a_tag_stored_with_an_off_spec_type() {
    let src: Tags = [tags::undefined(Tag::Make, b"SONY".to_vec())]
        .into_iter()
        .collect();
    let exif = sanitized(&src, true, None);
    let parsed = Tags::parse(&exif.tiff).expect("block parses");
    let make = parsed.get(Tag::Make).and_then(tags::text);
    assert_eq!(make.as_deref(), Some("SONY"));
}

#[test]
fn block_keeps_a_signed_gps_position_that_did_not_move() {
    let signed = |parts: [(i32, i32); 3]| Value::SRational(parts.map(Into::into).to_vec());
    let at = |tag: Tag, value: Value| Field {
        tag,
        ifd_num: In::PRIMARY,
        value,
    };
    let src: Tags = [
        tags::ascii(Tag::GPSLatitudeRef, "N"),
        at(Tag::GPSLatitude, signed([(60, 1), (23, 1), (51, 1)])),
        tags::ascii(Tag::GPSLongitudeRef, "E"),
        at(Tag::GPSLongitude, signed([(5, 1), (19, 1), (26, 1)])),
        tags::rationals(Tag::GPSAltitude, [(100, 1)]),
    ]
    .into_iter()
    .collect();
    let corrections = Corrections {
        location: crate::metadata::Location::Set {
            latitude: 60.0 + 23.0 / 60.0 + 51.0 / 3600.0,
            longitude: 5.0 + 19.0 / 60.0 + 26.0 / 3600.0,
        },
        ..Corrections::default()
    };
    let exif = block(&src, true, &corrections, None, true, (16, 16)).unwrap();
    assert!(exif.tags.get(Tag::GPSAltitude).is_some());
}

#[test]
fn a_credit_fills_what_the_camera_left_out() {
    let corrections = Corrections {
        credit: crate::metadata::Credit {
            creator: Some("Hanne Kristiansen".into()),
            copyright: Some("© 2026 Hanne Kristiansen".into()),
        },
        ..Corrections::default()
    };
    for (own, artist) in [
        (None, "Hanne Kristiansen"),
        (Some("   "), "Hanne Kristiansen"),
        (Some("Set In Camera"), "Set In Camera"),
    ] {
        let source: Tags = own
            .map(|text| tags::ascii(Tag::Artist, text))
            .into_iter()
            .collect();
        let exif = block(&source, true, &corrections, None, true, (16, 16)).unwrap();
        let text = |tag| exif.tags.get(tag).and_then(tags::text);
        assert_eq!(text(Tag::Artist).as_deref(), Some(artist));
        assert_eq!(
            text(Tag::Copyright).as_deref(),
            Some("© 2026 Hanne Kristiansen")
        );
    }
}

#[test]
fn a_copyright_with_only_an_editor_is_kept() {
    let own = Value::Ascii(vec![b" ".to_vec(), b"An Editor".to_vec()]);
    let source: Tags = [Field {
        tag: Tag::Copyright,
        ifd_num: In::PRIMARY,
        value: own,
    }]
    .into_iter()
    .collect();
    let corrections = Corrections {
        credit: crate::metadata::Credit {
            copyright: Some("From the import".into()),
            ..Default::default()
        },
        ..Corrections::default()
    };
    let exif = block(&source, true, &corrections, None, true, (16, 16)).unwrap();
    let Some(Value::Ascii(parts)) = exif.tags.get(Tag::Copyright).map(|field| &field.value) else {
        panic!("no copyright");
    };
    assert_eq!(parts.last().map(Vec::as_slice), Some(&b"An Editor"[..]));
}
