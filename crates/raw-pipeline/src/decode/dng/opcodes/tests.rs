use super::*;
use crate::decode::dng::tests::{gain_map_op, vignette_op, warp_op};

#[test]
fn single_plane_warp_applies_to_every_plane() {
    let warp = warp(&warp_op(1, [0.98, 0.1, -0.2, 0.05, 0.001, -0.002])).unwrap();
    assert!(!warp.is_split());
    assert_eq!(warp.planes[2].tangential, [0.001, -0.002]);
}

#[test]
fn warps_need_one_or_three_planes() {
    let plane = [0.9, 0.0, 0.0, 0.0, 0.0, 0.0];
    let accepted = [1, 2, 3, 4].map(|planes| warp(&warp_op(planes, plane)).is_some());
    assert_eq!(accepted, [true, false, true, false]);
}

#[test]
fn out_of_range_coefficients_are_rejected() {
    assert!(warp(&warp_op(1, [1e30, 0.0, 0.0, 0.0, 0.0, 0.0])).is_none());
    assert!(vignette(&vignette_op([1e6, 0.0, 0.0, 0.0, 0.0])).is_none());
    for gain in [5000.0, -1.0, f32::INFINITY, f32::NAN] {
        assert!(gain_map(&gain_map_op([0, 0, 4, 4], &[gain])).is_none());
    }
}

#[test]
fn gain_maps_need_an_area() {
    assert!(gain_map(&gain_map_op([4, 0, 4, 4], &[1.5])).is_none());
    assert!(gain_map(&gain_map_op([0, 4, 4, 4], &[1.5])).is_none());
    let map = gain_map(&gain_map_op([0, 0, 4, 4], &[1.5])).unwrap();
    assert_eq!((map.points, map.gains), ([1, 1], vec![1.5]));
}
