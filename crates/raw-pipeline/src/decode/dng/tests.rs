use super::*;
use crate::decode::Develop;
use crate::decode::raw::develop_raw;
use crate::geom::dng_warp::WarpPlane;
use raw_pipeline_testkit::fixtures::fixture_path;
use rawler::dng::opcodes::{
    AreaSpec, FixBadPixelsConstant, FixVignetteRadial, GainMap, WarpRectilinear,
    WarpRectilinearCoeffs,
};
use rawler::imgop::{Dim2, Point, Rect};
use rawler::rawimage::RawImageData;

pub(super) fn warp_op(planes: usize, plane: [f64; 6]) -> WarpRectilinear {
    let [k_r0, k_r1, k_r2, k_r3, k_t0, k_t1] = plane;
    let coeffs = WarpRectilinearCoeffs {
        k_r0,
        k_r1,
        k_r2,
        k_r3,
        k_t0,
        k_t1,
    };
    WarpRectilinear {
        version: 0,
        flags: 0,
        coeffs: vec![coeffs; planes],
        c_x: 0.5,
        c_y: 0.5,
    }
}

pub(super) fn vignette_op(k: [f64; 5]) -> FixVignetteRadial {
    FixVignetteRadial {
        version: 0,
        flags: 0,
        k,
        c_x: 0.4,
        c_y: 0.6,
    }
}

pub(super) fn gain_map_op([top, left, bottom, right]: [u32; 4], gains: &[f32]) -> GainMap {
    GainMap {
        version: 0,
        flags: 0,
        area: AreaSpec {
            top,
            left,
            bottom,
            right,
            plane: 0,
            planes: 1,
            row_pitch: 1,
            col_pitch: 1,
        },
        map_points_v: 1,
        map_points_h: gains.len() as u32,
        map_spacing_v: 1.0,
        map_spacing_h: 1.0,
        map_origin_v: 0.0,
        map_origin_h: 0.0,
        map_planes: 1,
        gain_map: gains.to_vec(),
    }
}

fn bad_list_op(points: Vec<(i32, i32)>, rects: Vec<(i32, i32, i32, i32)>) -> Opcode {
    Opcode::FixBadPixelsList(FixBadPixelsList {
        version: 0,
        flags: 0,
        bayer_phase: 0,
        points,
        rects,
    })
}

fn constant_op(constant: u32) -> FixBadPixelsConstant {
    FixBadPixelsConstant {
        version: 0,
        flags: 0,
        constant,
        bayer_phase: 0,
    }
}

fn from_ops(lists: [Vec<Opcode>; 3]) -> DngCorrections {
    let lists = lists.map(OpcodeList::new);
    DngCorrections::from_lists(lists.each_ref().map(Some))
}

fn raw_fixture(name: &str) -> RawImage {
    let bytes = std::fs::read(fixture_path(name)).unwrap();
    let source = rawler::rawsource::RawSource::new_from_slice(&bytes);
    rawler::decode(&source, &rawler::decoders::RawDecodeParams::default()).unwrap()
}

fn corrections(name: &str) -> DngCorrections {
    DngCorrections::of(&raw_fixture(name))
}

fn maps(c: &DngCorrections) -> Vec<(OpcodeStage, &gain::GainMap)> {
    c.gains
        .ops
        .iter()
        .filter_map(|staged| match &staged.gain {
            Gain::Map(map) => Some((staged.stage, map)),
            Gain::Radial(_) => None,
        })
        .collect()
}

fn radials(c: &DngCorrections) -> usize {
    c.gains
        .ops
        .iter()
        .filter(|staged| matches!(staged.gain, Gain::Radial(_)))
        .count()
}

#[test]
fn dji_fixture_carries_a_vignette_a_shared_warp_and_a_three_plane_map() {
    let c = corrections("DJI_FC7303_16-9.dng");
    assert_eq!(radials(&c), 1);
    let maps = maps(&c);
    assert_eq!(maps.len(), 1);
    assert_eq!(maps[0].0, OpcodeStage::List3);
    let staged: Vec<bool> = c.gains.ops.iter().map(|g| g.after_warp).collect();
    assert_eq!(staged, vec![false, true]);
    assert_eq!((maps[0].1.map_planes, maps[0].1.points), (3, [49, 65]));
    let warp = c.warp.as_ref().expect("DJI warp");
    assert!(!warp.is_split());
    assert!((warp.planes[0].radial[0] - 0.9844).abs() < 1e-4);
    assert_eq!(warp.center, [0.5, 0.5]);
    assert!(matches!(c.embedded_lens(true), EmbeddedLens::Warp(_)));
}

#[test]
fn nexus_fixture_carries_four_list_two_phase_maps() {
    let c = corrections("LG_Nexus_5X_4-3.dng");
    let maps = maps(&c);
    assert_eq!(maps.len(), 4);
    let origins: Vec<[u32; 2]> = maps
        .iter()
        .map(|(_, m)| [m.area.top, m.area.left])
        .collect();
    assert_eq!(origins, vec![[0, 0], [0, 1], [1, 0], [1, 1]]);
    assert!(
        maps.iter()
            .all(|(stage, m)| *stage == OpcodeStage::List2 && m.pitch == [2, 2])
    );
    assert_eq!(radials(&c), 0);
    assert!(c.warp.is_none());
    assert_eq!(c.embedded_lens(true), EmbeddedLens::Shading);
}

#[test]
fn iphone_fixture_reads_its_vignette_from_ifd0() {
    let c = corrections("Apple_iPhone_8_4-3.dng");
    assert_eq!(radials(&c), 1);
    assert!(maps(&c).is_empty());
    let Some(Gain::Radial(radial)) = c.gains.ops.first().map(|staged| &staged.gain) else {
        panic!("iPhone vignette missing");
    };
    assert!((radial.center[0] - 0.4949).abs() < 1e-3);
    assert!((radial.k[0] - 2.2472).abs() < 1e-3);
}

#[test]
fn files_without_opcodes_carry_no_corrections() {
    for name in [
        "Canon_EOS_5D_3-2.cr2",
        "Ricoh_GR_12bit_4-3.dng",
        "Leica_M8_8bit_8bit_uncompressed_3-2.dng",
    ] {
        let c = corrections(name);
        assert!(!c.has_gains() && c.warp.is_none(), "{name}");
        assert_eq!(c.embedded_lens(true), EmbeddedLens::Absent, "{name}");
    }
}

#[test]
fn opcodes_outside_their_stage_are_skipped() {
    let map = Opcode::GainMap(gain_map_op([0, 0, 4, 4], &[2.0]));
    let warp = Opcode::WarpRectilinear(warp_op(1, [0.9, 0.1, 0.0, 0.0, 0.0, 0.0]));
    let constant = Opcode::FixBadPixelsConstant(constant_op(0));
    let c = from_ops([
        vec![map, warp.clone()],
        vec![warp],
        vec![bad_list_op(vec![(3, 5)], Vec::new()), constant],
    ]);
    assert!(!c.has_gains());
    assert!(c.warp.is_none());
    assert!(c.bad_lists.is_empty() && c.bad_constant.is_none());
}

#[test]
fn identity_opcodes_are_dropped() {
    let c = from_ops([
        Vec::new(),
        vec![Opcode::GainMap(gain_map_op([0, 0, 4, 4], &[1.0; 4]))],
        vec![
            Opcode::FixVignetteRadial(vignette_op([0.0; 5])),
            Opcode::WarpRectilinear(warp_op(3, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0])),
        ],
    ]);
    assert!(!c.has_gains() && c.warp.is_none());
}

#[test]
fn only_the_first_warp_is_kept() {
    let warp = |k0: f64| Opcode::WarpRectilinear(warp_op(1, [k0, 0.0, 0.0, 0.0, 0.0, 0.0]));
    let c = from_ops([Vec::new(), Vec::new(), vec![warp(0.9), warp(0.8)]]);
    let kept = c.warp.expect("warp");
    assert_eq!(kept.planes[2].radial[0], 0.9);
    assert_ne!(kept.planes[0], WarpPlane::IDENTITY);
}

fn develop(name: &str, corrected: bool, develop: Develop) -> crate::frame::RawFrame {
    let raw = raw_fixture(name);
    let corrections = match corrected {
        true => DngCorrections::of(&raw),
        false => DngCorrections::default(),
    };
    develop_raw(raw, None, &corrections, develop).unwrap()
}

fn block_mean(frame: &crate::frame::RawFrame, [x0, y0]: [usize; 2]) -> f64 {
    let w = frame.meta.width;
    let cpp = frame.cpp;
    let sum: f64 = (y0..y0 + 64)
        .flat_map(|y| (x0 * cpp..(x0 + 64) * cpp).map(move |i| y * w * cpp + i))
        .map(|i| f64::from(frame.data[i]))
        .sum();
    sum / (64 * 64 * cpp) as f64
}

fn corner_lift(name: &str, mode: Develop) -> f64 {
    let plain = develop(name, false, mode);
    let fixed = develop(name, true, mode);
    let w = fixed.meta.width;
    let h = fixed.meta.height;
    let corner = [16, 16];
    let centre = [(w / 2 - 32) & !1, (h / 2 - 32) & !1];
    let ratio = |f: &crate::frame::RawFrame| block_mean(f, corner) / block_mean(f, centre);
    ratio(&fixed) / ratio(&plain)
}

#[test]
fn embedded_gains_lift_phone_and_drone_corners_on_both_decode_paths() {
    for (name, expected) in [
        ("Apple_iPhone_8_4-3.dng", 2.6),
        ("LG_Nexus_5X_4-3.dng", 2.6),
        ("DJI_FC7303_16-9.dng", 1.8),
    ] {
        let fast = corner_lift(name, Develop::Fast);
        let quality = corner_lift(name, Develop::Quality);
        assert!(fast > expected, "{name}: fast corner lift {fast:.3}");
        assert!(
            (quality / fast - 1.0).abs() < 0.03,
            "{name}: quality {quality:.3} vs fast {fast:.3}"
        );
    }
}

#[test]
fn decoded_frames_report_their_embedded_lens() {
    let lens = |name: &str| {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        crate::decode::decode(&bytes).unwrap().embedded_lens
    };
    assert!(lens("DJI_FC7303_16-9.dng").warp().is_some());
    assert_eq!(lens("LG_Nexus_5X_4-3.dng"), EmbeddedLens::Shading);
    assert_eq!(lens("Apple_iPhone_8_4-3.dng"), EmbeddedLens::Shading);
    assert_eq!(lens("Canon_EOS_5D_3-2.cr2"), EmbeddedLens::Absent);
}

#[test]
fn hostile_bad_pixel_lists_stop_at_the_budget() {
    let everything = bad_list_op(Vec::new(), vec![(i32::MIN, i32::MIN, i32::MAX, i32::MAX)]);
    let c = from_ops([vec![everything; 64], Vec::new(), Vec::new()]);
    let raw = raw_fixture("Sony_ILCE-7S_14bit_14bit_compressed_3-2.arw");
    assert_eq!(c.flagged_pixels(&raw).len(), 1 << 20);
}

#[test]
fn bad_pixel_sites_are_relative_to_the_active_area() {
    let bad = FixBadPixelsList {
        version: 0,
        flags: 0,
        bayer_phase: 0,
        points: vec![(3, 5), (0, 0), (-1, 4), (40, 5)],
        rects: vec![(2, 4, 4, 5)],
    };
    let origin = Point::new(4, 2);
    let sites: Vec<[usize; 2]> = flagged::listed_sites(&bad, origin, Dim2::new(8, 6)).collect();
    assert_eq!(sites, [[1, 1], [0, 0], [0, 1]]);
}

#[test]
fn a_malformed_required_opcode_fails_the_decode_without_a_panic() {
    let mut bytes = std::fs::read(fixture_path("DJI_FC7303_16-9.dng")).unwrap();
    let warp_header = [0, 0, 0, 1, 1, 3, 0, 0];
    let at = bytes
        .windows(warp_header.len())
        .position(|window| window == warp_header)
        .expect("WarpRectilinear header");
    bytes[at + 12..at + 16].copy_from_slice(&u32::MAX.to_be_bytes());
    bytes[at + 8..at + 12].fill(0);
    let refused = crate::decode::decode(&bytes);
    assert!(matches!(refused, Err(crate::PipelineError::Decode(_))));
}

#[test]
fn constant_bad_pixels_are_read_from_raw_values_in_the_active_area() {
    let mut raw = raw_fixture("Panasonic_DMC-LX7_1-1.rw2");
    let origin = Point::new(3, 1);
    raw.active_area = Some(Rect::new(origin, Dim2::new(8, 6)));
    let RawImageData::Integer(samples) = &mut raw.data else {
        panic!("integer samples");
    };
    samples.iter_mut().for_each(|v| *v = 100);
    samples[raw.width * 2 + 5] = 7;
    samples[0] = 7;
    let c = from_ops([
        vec![Opcode::FixBadPixelsConstant(constant_op(7))],
        Vec::new(),
        Vec::new(),
    ]);
    assert_eq!(c.flagged_pixels(&raw), [[2, 1]]);
}
