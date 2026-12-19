use super::{GainImage, SdrBase, source_gain};
use crate::decode::bitmap::hdr::params::GainMapParams;

fn params(min: f32, max: f32, offset: f32) -> GainMapParams {
    GainMapParams {
        min: [min; 3],
        max: [max; 3],
        gamma: [1.0; 3],
        offset_sdr: [offset; 3],
        offset_hdr: [offset; 3],
        capacity_min: 0.0,
        capacity_max: max,
    }
}

fn grey(width: usize, height: usize, level: u8) -> Vec<u8> {
    vec![level; width * height * 3]
}

#[test]
fn recovery_maps_linearly_between_the_gain_bounds() {
    let rgb = grey(4, 2, 188);
    let base = SdrBase {
        width: 4,
        height: 2,
        rgb8: &rgb,
    };
    let gain = GainImage::from_u8(2, 1, 1, &[0, 255]).unwrap();
    let plane = source_gain(&params(0.0, 2.0, 0.0), &gain, &base);
    assert_eq!((plane.width, plane.height), (2, 1));
    assert_eq!(plane.log2[0].to_f32(), 0.0);
    assert!((plane.log2[1].to_f32() - 2.0).abs() < 1e-3);
}

#[test]
fn offsets_shrink_the_gain_in_shadows_only() {
    let p = params(0.0, 2.0, 1.0 / 64.0);
    let gain = GainImage::from_u8(1, 1, 1, &[255]).unwrap();
    let at = |level: u8| {
        let rgb = grey(2, 2, level);
        let base = SdrBase {
            width: 2,
            height: 2,
            rgb8: &rgb,
        };
        source_gain(&p, &gain, &base).log2[0].to_f32()
    };
    let bright = at(230);
    let shadow = at(20);
    assert!((bright - 2.0).abs() < 0.05, "{bright}");
    assert!(shadow > 2.0, "{shadow}");
}

#[test]
fn black_pixels_take_the_plain_gain() {
    let rgb = grey(2, 2, 0);
    let base = SdrBase {
        width: 2,
        height: 2,
        rgb8: &rgb,
    };
    let gain = GainImage::from_u8(1, 1, 1, &[128]).unwrap();
    let plane = source_gain(&params(0.0, 2.0, 1.0 / 64.0), &gain, &base);
    assert!((plane.log2[0].to_f32() - 2.0 * 128.0 / 255.0).abs() < 1e-2);
}

#[test]
fn a_gain_image_must_match_its_declared_size() {
    assert!(GainImage::from_u8(2, 2, 1, &[0; 3]).is_none());
    assert!(GainImage::from_u8(0, 2, 1, &[]).is_none());
    assert!(GainImage::from_u8(1, 1, 3, &[1, 2, 3]).is_some());
}
