use half::f16;
use raw_pipeline_testkit::fixtures::fixture_path;

use super::{MPF, find, gain_map};
use crate::encode::gain_map::attach_gain_map;
use crate::encode::{ImageRgb8, encode_jpeg_rgb};
use crate::frame::{JpegSubsampling, OutputColorSpace};
use crate::hdr::GainPlane;

const W: u32 = 64;
const H: u32 = 32;

fn exported(peak: f32) -> Vec<u8> {
    exported_between(0.0, peak)
}

fn exported_between(low: f32, peak: f32) -> Vec<u8> {
    let rgb = vec![160u8; (W * H * 3) as usize];
    let primary = encode_jpeg_rgb(
        ImageRgb8 {
            rgb: &rgb,
            width: W,
            height: H,
        },
        95,
        JpegSubsampling::Chroma444,
        OutputColorSpace::SRgb,
        None,
    )
    .unwrap();
    let plane = GainPlane {
        width: W,
        height: H,
        log2: (0..W * H)
            .map(|i| f16::from_f32(low + (peak - low) * (i % W) as f32 / (W - 1) as f32))
            .collect(),
        headroom_stops: 4.0,
    };
    attach_gain_map(&primary, &plane, 95).unwrap()
}

#[test]
fn our_gain_map_export_reads_back() {
    let (params, image) = gain_map(&exported(2.5), (W as usize, H as usize)).unwrap();
    assert!((params.headroom_stops() - 4.0).abs() < 1e-4);
    assert_eq!((image.width, image.height, image.channels), (64, 32, 1));
    let right = image.recovery[(W - 1) as usize];
    assert!(
        image.recovery[0] < 0.02 && (right - 2.5 / 4.0).abs() < 0.02,
        "{right}"
    );
}

#[test]
fn a_gain_map_larger_than_its_base_is_refused() {
    assert!(gain_map(&exported(2.0), (W as usize - 1, H as usize)).is_none());
}

#[test]
fn the_container_directory_finds_the_gain_map_without_mpf() {
    let jpeg = exported(2.0);
    let mpf = find(&jpeg, super::APP2, MPF).unwrap();
    let end = mpf.at + 2 + mpf.payload.len() + 2;
    let stripped = [&jpeg[..mpf.at], &jpeg[end..]].concat();
    let (params, _) = gain_map(&stripped, (W as usize, H as usize)).unwrap();
    assert!((params.headroom_stops() - 4.0).abs() < 1e-4);
}

#[test]
fn an_ultra_hdr_camera_file_reads_its_per_channel_gain_map() {
    let data = std::fs::read(fixture_path("seine_sdr_gainmap_srgb.jpg")).unwrap();
    let (params, image) = gain_map(&data, (400, 300)).unwrap();
    assert!((params.headroom_stops() - 1.3).abs() < 1e-4);
    assert_eq!(image.channels, 3);
    assert!(params.min[2] < params.min[0]);
}

#[test]
fn a_plain_jpeg_has_no_gain_map() {
    let data = std::fs::read(fixture_path("paris_lightroom.jpg")).unwrap();
    assert!(gain_map(&data, (4096, 4096)).is_none());
    assert!(gain_map(&[0xFF, 0xD8, 0xFF, 0xE2, 0x00], (8, 8)).is_none());
}

#[test]
fn darkening_gains_survive_the_export() {
    let (params, image) = gain_map(&exported_between(-1.0, 2.0), (W as usize, H as usize)).unwrap();
    assert!((params.min[0] + 1.0).abs() < 1e-4, "{:?}", params.min);
    let first = params.min[0] + (params.max[0] - params.min[0]) * image.recovery[0];
    assert!((first + 1.0).abs() < 0.02, "{first}");
}
