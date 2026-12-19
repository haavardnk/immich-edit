use half::f16;

use super::read::{find, iso_gain_map, mp_entries, segments, xmp_attr};
use super::*;
use crate::encode::jpeg::{attach_gain_map, attach_to_output};
use crate::encode::{ImageRgb8, encode_jpeg_rgb};
use crate::frame::{JpegSubsampling, OutputColorSpace, OutputFormat};

const ISO_URN: &[u8] = b"urn:iso:std:iso:ts:21496:-1\0";

fn ramp_plane(width: u32, height: u32, peak: f32) -> GainPlane {
    let log2 = (0..height)
        .flat_map(|_| (0..width).map(move |x| f16::from_f32(peak * x as f32 / (width - 1) as f32)))
        .collect();
    GainPlane {
        width,
        height,
        log2,
        headroom_stops: 4.0,
    }
}

fn primary(width: u32, height: u32) -> Vec<u8> {
    let rgb: Vec<u8> = (0..width * height * 3).map(|i| (i % 251) as u8).collect();
    let image = ImageRgb8 {
        rgb: &rgb,
        width,
        height,
    };
    encode_jpeg_rgb(
        image,
        90,
        JpegSubsampling::Chroma420,
        OutputColorSpace::DisplayP3,
        None,
    )
    .unwrap()
}

const QUALITY: i32 = 95;

fn decode_gray(jpeg: &[u8]) -> turbojpeg::Image<Vec<u8>> {
    turbojpeg::decompress(jpeg, turbojpeg::PixelFormat::GRAY).unwrap()
}

#[test]
fn the_index_points_at_both_images() {
    let base = primary(96, 64);
    let file = attach_gain_map(&base, &ramp_plane(96, 64, 2.5), QUALITY).unwrap();
    let mpf = find(&file, APP2, b"MPF\0").expect("MPF segment");
    let entries = mp_entries(mpf.payload);
    let header_at = mpf.at + 8;
    let [first, second] = entries.as_slice() else {
        panic!("expected two entries, got {entries:?}");
    };
    if (first.attribute, first.offset) != (0x0003_0000, 0) || second.attribute != 0 {
        panic!("unexpected entries {entries:?}");
    }
    let gain_at = header_at + second.offset as usize;
    if first.size as usize != gain_at || gain_at + second.size as usize != file.len() {
        panic!(
            "entries {entries:?} do not tile a {}-byte file at {gain_at}",
            file.len()
        );
    }
    if file[gain_at..gain_at + 2] != [0xFF, 0xD8] || file[gain_at - 2..gain_at] != [0xFF, 0xD9] {
        panic!("the second entry does not start a jpeg");
    }
    let xmp = find(&file, APP1, XMP_SIGNATURE).expect("primary xmp");
    let xmp = std::str::from_utf8(&xmp.payload[XMP_SIGNATURE.len()..]).unwrap();
    if xmp_attr(xmp, "Item:Length") != Some(second.size.to_string().as_str())
        || xmp_attr(xmp, "hdrgm:Version") != Some("1.0")
    {
        panic!("primary xmp disagrees with the index: {xmp}");
    }
    let iso = find(&file, APP2, ISO_URN).expect("primary iso");
    if iso.payload != [ISO_URN, &[0, 0, 0, 0]].concat() {
        panic!("primary iso should be versions only: {:?}", iso.payload);
    }
}

#[test]
fn gain_map_metadata_goes_before_the_icc_profile() {
    let file = attach_gain_map(&primary(32, 32), &ramp_plane(32, 32, 1.0), QUALITY).unwrap();
    let order: Vec<&[u8]> = segments(&file)
        .iter()
        .filter(|s| (0xE0..=0xEF).contains(&s.marker))
        .map(|s| &s.payload[..4])
        .collect();
    let expected: [&[u8]; 5] = [b"http", b"urn:", b"MPF\0", b"ICC_", b"JFIF"];
    if order != expected {
        panic!("segment order {order:?}");
    }
}

#[test]
fn the_sdr_base_decodes_unchanged() {
    let base = primary(80, 48);
    let file = attach_gain_map(&base, &ramp_plane(80, 48, 2.0), QUALITY).unwrap();
    let rgb = |jpeg: &[u8]| {
        turbojpeg::decompress(jpeg, turbojpeg::PixelFormat::RGB)
            .unwrap()
            .pixels
    };
    let first = mp_entries(find(&file, APP2, b"MPF\0").unwrap().payload)[0].size as usize;
    if rgb(&base) != rgb(&file[..first]) {
        panic!("the base pixels changed");
    }
}

#[test]
fn the_gain_map_spans_the_photos_hdr_limit() {
    let (width, height) = (120, 40);
    let plane = GainPlane {
        headroom_stops: 3.0,
        ..ramp_plane(width, height, 1.5)
    };
    let file = attach_gain_map(&primary(width, height), &plane, QUALITY).unwrap();
    let mpf = find(&file, APP2, b"MPF\0").unwrap();
    let second = &mp_entries(mpf.payload)[1];
    let gain = &file[mpf.at + 8 + second.offset as usize..];
    let iso = find(gain, APP2, ISO_URN).expect("gain map iso");
    let iso = iso_gain_map(iso.payload, ISO_URN.len());
    let expected = [0.0, 3.0, 0.0, 3.0, 1.0, 0.0, 0.0];
    let close = iso
        .fields
        .iter()
        .zip(expected)
        .all(|(a, b)| (a - b).abs() < 1e-5);
    if iso.flags != 0x40 || iso.fields.len() != 7 || !close {
        panic!("gain map iso {iso:?}");
    }
    let xmp = find(gain, APP1, XMP_SIGNATURE).expect("gain map xmp");
    let xmp = std::str::from_utf8(&xmp.payload[XMP_SIGNATURE.len()..]).unwrap();
    if xmp_attr(xmp, "hdrgm:GainMapMax") != Some("3")
        || xmp_attr(xmp, "hdrgm:HDRCapacityMax") != Some("3")
    {
        panic!("gain map xmp {xmp}");
    }
    let map = decode_gray(gain);
    if (map.width, map.height) != (width as usize, height as usize) {
        panic!("map is {}x{}", map.width, map.height);
    }
    let worst = (0..map.width)
        .map(|x| {
            let expected = 1.5 * x as f32 / (width - 1) as f32;
            (map.pixels[x] as f32 / 255.0 * 3.0 - expected).abs()
        })
        .fold(0.0f32, f32::max);
    if worst > 0.03 {
        panic!("gain off by {worst} stops");
    }
}

#[test]
fn only_jpeg_output_carries_the_gain_map() {
    let base = primary(48, 32);
    let plane = ramp_plane(48, 32, 2.0);
    let jpeg = OutputFormat::Jpeg {
        quality: 90,
        subsampling: JpegSubsampling::Chroma444,
    };
    let attached = attach_to_output(base.clone(), (48, 32), &jpeg, Some(&plane)).unwrap();
    if find(&attached, APP2, b"MPF\0").is_none() {
        panic!("a jpeg with a gain plane got no gain map");
    }
    for (format, gain) in [(&jpeg, None), (&OutputFormat::Rgb8, Some(&plane))] {
        if attach_to_output(base.clone(), (48, 32), format, gain).unwrap() != base {
            panic!("{format:?} with gain {} changed the bytes", gain.is_some());
        }
    }
    if attach_to_output(base, (96, 64), &jpeg, Some(&plane)).is_ok() {
        panic!("a plane of the wrong size was accepted");
    }
}
