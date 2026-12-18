use half::f16;

use super::{BrowserImage, browser_frame};
use crate::encode::jpeg::attach_gain_map;
use crate::encode::{ImageRgba8, encode_jpeg_rgba};
use crate::frame::Pixels;
use crate::frame::{JpegSubsampling, OutputColorSpace, RawFrame, RenderOptions};
use crate::hdr::range::paint;
use crate::hdr::{GainPlane, SourceGain};

const W: u32 = 96;
const H: u32 = 64;

fn rgba() -> Vec<u8> {
    (0..W * H)
        .flat_map(|i| {
            let (x, y) = (i % W, i / W);
            [
                (x * 255 / (W - 1)) as u8,
                (y * 255 / (H - 1)) as u8,
                128,
                255,
            ]
        })
        .collect()
}

fn plane() -> GainPlane {
    GainPlane {
        width: W,
        height: H,
        log2: (0..W * H)
            .map(|i| f16::from_f32(2.5 * (i % W) as f32 / (W - 1) as f32))
            .collect(),
        headroom_stops: 3.0,
    }
}

fn opts(space: OutputColorSpace) -> RenderOptions {
    RenderOptions {
        output_color_space: space,
        hdr: true,
        ..RenderOptions::default()
    }
}

fn jpeg(gain: Option<&GainPlane>, opts: &RenderOptions) -> Vec<u8> {
    match browser_frame(rgba(), (W, H), gain, opts).unwrap().image {
        BrowserImage::Jpeg(bytes) => bytes,
        BrowserImage::Rgba(_) => panic!("an hdr frame came back as pixels"),
    }
}

fn opened(bytes: &[u8]) -> (RawFrame, SourceGain) {
    let frame = crate::decode::decode(bytes).unwrap();
    let gain = frame
        .meta
        .source_hdr
        .as_ref()
        .and_then(|s| s.gain.as_deref())
        .cloned()
        .unwrap_or_else(|| panic!("the frame has no gain map"));
    (frame, gain)
}

fn mean_abs(a: impl Iterator<Item = f32>, b: impl Iterator<Item = f32>) -> f32 {
    let (sum, n) = a
        .zip(b)
        .fold((0.0, 0), |(s, n), (x, y)| (s + (x - y).abs(), n + 1));
    sum / n.max(1) as f32
}

fn server_jpeg(space: OutputColorSpace) -> Vec<u8> {
    let rgba = rgba();
    let primary = encode_jpeg_rgba(
        ImageRgba8 {
            rgba: &rgba,
            width: W,
            height: H,
        },
        i32::from(super::BROWSER_JPEG_QUALITY),
        JpegSubsampling::Chroma444,
        space,
        None,
    )
    .unwrap();
    attach_gain_map(&primary, &plane(), i32::from(super::BROWSER_JPEG_QUALITY)).unwrap()
}

#[test]
fn a_frame_without_a_gain_keeps_its_pixels() {
    let frame = browser_frame(rgba(), (W, H), None, &opts(OutputColorSpace::SRgb)).unwrap();
    match frame.image {
        BrowserImage::Rgba(pixels) if pixels == rgba() => {}
        _ => panic!("an sdr frame changed"),
    }
    if frame.hdr_histogram.is_some() || !frame.timings.is_empty() {
        panic!("an sdr frame carried hdr extras");
    }
}

#[test]
fn an_hdr_frame_opens_like_the_server_preview() {
    for space in [OutputColorSpace::SRgb, OutputColorSpace::DisplayP3] {
        let (browser, browser_gain) = opened(&jpeg(Some(&plane()), &opts(space)));
        let (server, server_gain) = opened(&server_jpeg(space));
        let sdr = mean_abs(browser.data.iter().copied(), server.data.iter().copied());
        let gain = mean_abs(
            browser_gain.log2.iter().map(|v| v.to_f32()),
            server_gain.log2.iter().map(|v| v.to_f32()),
        );
        let headroom = browser.meta.source_hdr.as_ref().unwrap().headroom_stops;
        if sdr > 0.01 || gain > 0.05 || (headroom - 3.0).abs() > 1e-3 {
            panic!(
                "{space:?}: browser frame differs (sdr {sdr}, gain {gain}, headroom {headroom})"
            );
        }
        if !bytes_contain(&jpeg(Some(&plane()), &opts(space)), space.icc_profile()) {
            panic!("{space:?}: the browser frame lacks its profile");
        }
    }
}

#[test]
fn the_range_view_paints_pixels_like_the_server() {
    let opts = RenderOptions {
        hdr_range: true,
        histogram: true,
        ..opts(OutputColorSpace::SRgb)
    };
    let frame = browser_frame(rgba(), (W, H), Some(&plane()), &opts).unwrap();
    let BrowserImage::Rgba(pixels) = frame.image else {
        panic!("the range view came back as a jpeg");
    };
    let rgba = rgba();
    let painted = paint(
        Pixels::Rgba8(&rgba),
        opts.output_color_space.spec().transfer,
        &plane(),
    );
    let expected: Vec<u8> = painted
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, 255])
        .collect();
    if pixels != expected || frame.hdr_histogram.is_none() || frame.timings.is_empty() {
        panic!("the range view differs from the server paint");
    }
}

fn bytes_contain(haystack: &[u8], needle: &[u8]) -> bool {
    let probe = &needle[..64];
    haystack.windows(probe.len()).any(|w| w == probe)
}
