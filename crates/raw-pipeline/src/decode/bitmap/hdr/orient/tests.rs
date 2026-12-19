use super::{Transform, like_primary};
use crate::decode::bitmap::hdr::plane::GainImage;

fn image(channels: usize) -> GainImage {
    GainImage {
        width: 3,
        height: 2,
        channels,
        recovery: (0..6 * channels).map(|v| v as f32).collect(),
    }
}

fn values(gain: &GainImage) -> (usize, usize, Vec<f32>) {
    (gain.width, gain.height, gain.recovery.clone())
}

#[test]
fn each_transform_moves_pixels_like_the_primary() {
    let cases = [
        (
            Transform::RotateCcw(90),
            (2, 3, vec![2.0, 5.0, 1.0, 4.0, 0.0, 3.0]),
        ),
        (
            Transform::RotateCcw(180),
            (3, 2, vec![5.0, 4.0, 3.0, 2.0, 1.0, 0.0]),
        ),
        (
            Transform::RotateCcw(270),
            (2, 3, vec![3.0, 0.0, 4.0, 1.0, 5.0, 2.0]),
        ),
        (
            Transform::MirrorLeftRight,
            (3, 2, vec![2.0, 1.0, 0.0, 5.0, 4.0, 3.0]),
        ),
        (
            Transform::MirrorTopBottom,
            (3, 2, vec![3.0, 4.0, 5.0, 0.0, 1.0, 2.0]),
        ),
    ];
    for (transform, expected) in cases {
        assert_eq!(
            values(&like_primary(image(1), &[transform], &[])),
            expected,
            "{transform:?}"
        );
    }
}

#[test]
fn channels_travel_together() {
    let turned = like_primary(image(3), &[Transform::RotateCcw(90)], &[]);
    assert_eq!((turned.width, turned.height), (2, 3));
    assert_eq!(&turned.recovery[..6], &[6.0, 7.0, 8.0, 15.0, 16.0, 17.0]);
}

#[test]
fn a_gain_map_with_its_own_transforms_is_left_alone() {
    let own = [Transform::RotateCcw(90)];
    assert_eq!(
        values(&like_primary(image(1), &own, &own)),
        values(&image(1))
    );
    assert_eq!(values(&like_primary(image(1), &[], &[])), values(&image(1)));
}
