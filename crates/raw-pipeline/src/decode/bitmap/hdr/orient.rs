use super::plane::GainImage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::decode) enum Transform {
    RotateCcw(u16),
    MirrorLeftRight,
    MirrorTopBottom,
}

fn remap(
    gain: &GainImage,
    width: usize,
    height: usize,
    at: impl Fn(usize, usize) -> usize,
) -> GainImage {
    let channels = gain.channels;
    let recovery = Vec::from_fn(width * height * channels, |i| {
        let pixel = i / channels;
        gain.recovery[at(pixel % width, pixel / width) * channels + i % channels]
    });
    GainImage {
        width,
        height,
        channels,
        recovery,
    }
}

fn apply(gain: GainImage, transform: Transform) -> GainImage {
    let (w, h) = (gain.width, gain.height);
    match transform {
        Transform::RotateCcw(90) => remap(&gain, h, w, |x, y| x * w + (w - 1 - y)),
        Transform::RotateCcw(180) => remap(&gain, w, h, |x, y| (h - 1 - y) * w + (w - 1 - x)),
        Transform::RotateCcw(270) => remap(&gain, h, w, |x, y| (h - 1 - x) * w + y),
        Transform::MirrorLeftRight => remap(&gain, w, h, |x, y| y * w + (w - 1 - x)),
        Transform::MirrorTopBottom => remap(&gain, w, h, |x, y| (h - 1 - y) * w + x),
        Transform::RotateCcw(_) => gain,
    }
}

pub(in crate::decode) fn like_primary(
    gain: GainImage,
    primary: &[Transform],
    own: &[Transform],
) -> GainImage {
    if !own.is_empty() {
        return gain;
    }
    primary.iter().fold(gain, |gain, t| apply(gain, *t))
}

#[cfg(test)]
mod tests;
