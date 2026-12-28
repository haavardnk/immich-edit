use super::*;
use rawler::decoders::Camera;
use rawler::imgop::{Point, Rect};
use rawler::rawimage::{BlackLevel, CFAConfig, WhiteLevel};

const BLACK: [u16; 4] = [10, 20, 30, 40];
const WHITE: u32 = 1040;

fn mosaic(width: usize, height: usize, samples: Vec<u16>) -> RawImage {
    let camera = Camera {
        cfa: CFA::new("RGGB"),
        ..Camera::default()
    };
    let photometric = RawPhotometricInterpretation::Cfa(CFAConfig::new_from_camera(&camera));
    RawImage::new_with_data(
        camera,
        RawImageData::Integer(samples),
        width,
        height,
        1,
        [1.0; 4],
        photometric,
        Some(BlackLevel::new(&BLACK, 2, 2, 1)),
        Some(WhiteLevel::new(vec![WHITE])),
        false,
    )
}

#[test]
fn an_odd_active_area_keeps_black_levels_and_colours_on_their_photosites() {
    let (width, height) = (16, 12);
    let levels = |x: usize, y: usize| [0.1, 0.2, 0.3, 0.4][y % 2 * 2 + x % 2];
    let samples = Vec::from_fn(width * height, |i| {
        let (x, y) = (i % width, i / width);
        let black = f32::from(BLACK[y % 2 * 2 + x % 2]);
        (black + levels(x, y) * 1000.0).round() as u16
    });
    let mut raw = mosaic(width, height, samples);
    let origin = Point::new(3, 1);
    raw.active_area = Some(Rect::new(origin, Dim2::new(10, 8)));
    assert_eq!(mosaic_cfa(&raw).unwrap().0.shift(3, 1).name, "BGGR");
    let data = linear_active_area(raw).unwrap();
    assert_eq!(data.len(), 80);
    for (i, value) in data.iter().enumerate() {
        let expected = levels(origin.x + i % 10, origin.y + i / 10);
        assert!(
            (value - expected).abs() < 0.02,
            "{i}: {value} vs {expected}"
        );
    }
}

#[test]
fn narrow_staggered_sensors_are_charged_for_the_rotated_grid() {
    let (width, height) = (64, 4000);
    let mut raw = mosaic(width, height, vec![0; width * height]);
    let RawPhotometricInterpretation::Cfa(config) = &mut raw.photometric else {
        panic!("mosaic");
    };
    config.layout = CFALayout::StaggeredC;
    let rotated = ((width + height) / 2).pow(2) as u64;
    assert!(frame_bytes(&raw, Develop::Fast) > rotated * 12);
}

#[test]
fn the_baseline_exposure_reads_as_bounded_stops() {
    let read = |n: i32, d: i32| baseline_ev(Some(SRational::new(n, d)));
    assert_eq!(read(-3, 4), -0.75);
    assert_eq!(read(1, 0), 0.0);
    assert_eq!(read(400, 1), MAX_BASELINE_EV);
    assert_eq!(baseline_ev(None), 0.0);
}
