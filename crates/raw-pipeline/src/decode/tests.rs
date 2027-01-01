use super::Develop;
use super::bitmap::{Bitmap, InputFormat, is_video_container, sniff_format};
use crate::PipelineError;
use crate::encode::{ImageRgb8, encode_png8};
use crate::frame::{OutputColorSpace, PngCompression};
use crate::math::srgb_to_linear;
use raw_pipeline_testkit::fixtures::fixture_path;
use rawler::cfa::CFA;

const XTRANS: &str = "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG";

#[test]
fn sniff_known_magics() {
    let cases: &[(&[u8], InputFormat)] = &[
        (&[0xFF, 0xD8, 0xFF, 0xE0], InputFormat::Jpeg),
        (b"\x89PNG\r\n\x1a\n", InputFormat::Png),
        (b"II*\0", InputFormat::Tiff),
        (b"MM\0*", InputFormat::Tiff),
        (b"RIFF\0\0\0\0WEBP", InputFormat::Webp),
        (b"\0\0\0\x20ftypheic", InputFormat::Heif),
        (b"\0\0\0\x20ftypmif1", InputFormat::Heif),
        (b"\0\0\0\x20ftypavif", InputFormat::Heif),
        (&[0xFF, 0x0A], InputFormat::Jxl),
        (b"\0\0\0\x0CJXL \r\n\x87\n", InputFormat::Jxl),
        (b"GIF87a", InputFormat::Gif),
        (b"GIF89a", InputFormat::Gif),
        (b"BM\0\0", InputFormat::Bmp),
    ];
    for (bytes, expected) in cases {
        if sniff_format(bytes) != Some(*expected) {
            panic!(
                "sniff failed for {expected:?}: got {:?}",
                sniff_format(bytes)
            );
        }
    }
}

#[test]
fn sniff_unknown_returns_none() {
    if sniff_format(b"not-an-image").is_some() {
        panic!("unknown bytes should not sniff");
    }
}

#[test]
fn video_containers_are_rejected_as_unsupported() {
    let videos: &[&[u8]] = &[
        b"\0\0\0\x18ftypmp42\0\0\0\0",
        b"\0\0\0\x18ftypisom\0\0\0\0",
        b"\0\0\0\x14ftypqt  \0\0\0\0",
        b"\x1A\x45\xDF\xA3\x01\x00\x00\x00",
        b"RIFF\0\0\0\0AVI ",
        b"FLV\x01\x05\0\0\0\x09",
        b"OggS\0\x02\0\0",
    ];
    for bytes in videos {
        assert!(is_video_container(bytes));
        assert!(matches!(
            super::decode(bytes),
            Err(PipelineError::Unsupported(_))
        ));
    }
    assert!(!is_video_container(b"\0\0\0\x20ftypheic"));
    assert!(!is_video_container(b"\0\0\0\x20ftypcrx "));
    assert!(!is_video_container(b"RIFF\0\0\0\0WEBP"));
}

#[test]
fn png_decodes_every_colour_type() {
    let palette: &[u8] = &[50, 50, 50, 255, 255, 255];
    let cases: [(png::ColorType, png::BitDepth, &[u8]); 4] = [
        (
            png::ColorType::GrayscaleAlpha,
            png::BitDepth::Eight,
            &[50, 255, 255, 0],
        ),
        (
            png::ColorType::GrayscaleAlpha,
            png::BitDepth::Sixteen,
            &[50, 0, 255, 255, 255, 255, 0, 0],
        ),
        (
            png::ColorType::Grayscale,
            png::BitDepth::One,
            &[0b0100_0000],
        ),
        (png::ColorType::Indexed, png::BitDepth::Eight, &[0, 1]),
    ];
    for (color, depth, pixels) in cases {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(color);
        encoder.set_depth(depth);
        if color == png::ColorType::Indexed {
            encoder.set_palette(palette);
        }
        encoder
            .write_header()
            .unwrap()
            .write_image_data(pixels)
            .unwrap();
        let frame = match super::decode_image(&bytes, None, None) {
            Ok(frame) => frame,
            Err(e) => panic!("{color:?} {depth:?}: {e}"),
        };
        let grey = frame.data.len() == 6
            && frame
                .data
                .as_chunks::<3>()
                .0
                .iter()
                .all(|p| (p[0] - p[1]).abs() < 0.01 && (p[0] - p[2]).abs() < 0.01);
        if !grey || frame.data[3] - frame.data[0] < 0.3 {
            panic!(
                "{color:?} {depth:?}: not a dark-to-bright 2x1 grey frame: {:?}",
                frame.data
            );
        }
    }
}

#[test]
fn rgb8_decode_dithers_deterministically() {
    let flat = vec![128u8; 64 * 64 * 3];
    let first = Bitmap::rgb8(flat.clone(), 64, 64).into_frame(None);
    let second = Bitmap::rgb8(flat, 64, 64).into_frame(None);
    if first.data != second.data {
        panic!("dither must be deterministic across decodes");
    }
    let exact = srgb_to_linear(128.0 / 255.0);
    if first.data.iter().all(|v| *v == exact) {
        panic!("flat patch was left undithered");
    }
    let mean = first.data.iter().sum::<f32>() / first.data.len() as f32;
    let step = srgb_to_linear(129.0 / 255.0) - exact;
    if (mean - exact).abs() > step * 0.05 {
        panic!("dither shifted the mean by {} (step {step})", mean - exact);
    }
    let worst = first
        .data
        .iter()
        .map(|v| (v - exact).abs())
        .fold(0.0f32, f32::max);
    if worst > step {
        panic!("dither exceeded one source LSB: {worst} > {step}");
    }
}

#[test]
fn cfa_shift_offsets_by_x_then_y() {
    let cases = [XTRANS, "RGGB", "BGGR"]
        .into_iter()
        .flat_map(|name| [(0, 0), (1, 0), (0, 1), (2, 3), (7, 11)].map(|(dx, dy)| (name, dx, dy)));
    for (name, dx, dy) in cases {
        let cfa = CFA::new(name);
        let shifted = cfa.shift(dx, dy);
        let dim = cfa.width;
        let wrong = (0..dim * dim).find(|&i| {
            let x = i % dim;
            let y = i / dim;
            shifted.name.as_bytes()[i]
                != cfa.name.as_bytes()[((y + dy) % dim) * dim + (x + dx) % dim]
        });
        if let Some(i) = wrong {
            panic!(
                "{name} shifted by {dx},{dy} is '{}', wrong at index {i}",
                shifted.name
            );
        }
    }
}

fn admits_exactly(name: &str, data: &[u8], develop: Develop) {
    let frame = match super::decode_within(data, develop, None) {
        Ok(frame) => frame,
        Err(e) => panic!("{name} {develop:?}: {e}"),
    };
    let frame_bytes = size_of_val(frame.data.as_slice()) as u64;
    match super::decode_within(data, develop, Some(frame_bytes - 1)) {
        Err(PipelineError::OverBudget(message)) if message.contains("decoding this photo") => {}
        Err(e) => panic!("{name} {develop:?}: refused with the wrong error: {e}"),
        Ok(_) => panic!("{name} {develop:?}: a frame over the budget was decoded"),
    }
    if let Err(e) = super::decode_within(data, develop, Some(frame_bytes)) {
        panic!("{name} {develop:?}: a frame at the budget was refused: {e}");
    }
}

#[test]
fn a_frame_over_the_memory_budget_is_refused_before_it_is_built() {
    for name in [
        "Canon_EOS_5D_3-2.cr2",
        "Fujifilm_X-T2_14bit_14bit_compressed_3-2.raf",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        for develop in [Develop::Fast, Develop::Quality] {
            admits_exactly(name, &bytes, develop);
        }
    }
    let rgb = vec![100u8; 64 * 48 * 3];
    let image = ImageRgb8 {
        rgb: &rgb,
        width: 64,
        height: 48,
    };
    let png = encode_png8(image, PngCompression::Fast, OutputColorSpace::SRgb, None).unwrap();
    admits_exactly("png", &png, Develop::Fast);
}

#[test]
fn a_bitmap_header_over_the_memory_budget_is_refused_before_decoding() {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 30_000, 30_000);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_chunk(png::chunk::IDAT, &[0x78, 0x9c]).unwrap();
    drop(writer);
    match super::decode_within(&bytes, Develop::Fast, Some(64 << 20)) {
        Err(PipelineError::OverBudget(_)) => {}
        Err(e) => panic!("refused with the wrong error: {e}"),
        Ok(_) => panic!("a header-only PNG decoded"),
    }
}

#[test]
fn staggered_sensors_decode_upright_within_the_camera_crop() {
    let bytes = std::fs::read(fixture_path("Fujifilm_FinePix_S5000_4-3.raf")).unwrap();
    for develop in [Develop::Fast, Develop::Quality] {
        let frame = super::decode_within(&bytes, develop, None).unwrap();
        let (w, h) = (frame.meta.width, frame.meta.height);
        assert_eq!(frame.data.len(), w * h * 3);
        assert!((w as f32 / h as f32 - 4.0 / 3.0).abs() < 0.02, "{w}x{h}");
        let corner = [0, w - 1, (h - 1) * w, h * w - 1];
        for i in corner {
            let pixel = &frame.data[i * 3..i * 3 + 3];
            assert!(
                pixel.iter().all(|v| (0.001..0.9).contains(v)),
                "{i}: {pixel:?}"
            );
        }
    }
}

#[test]
fn quality_frames_demosaic_like_the_preview() {
    let bytes = std::fs::read(fixture_path("Panasonic_DMC-LX7_1-1.rw2")).unwrap();
    let fast = super::decode(&bytes).unwrap();
    let quality = super::decode_quality(&bytes).unwrap();
    let preview = crate::cpu::demosaic::mosaic_to_rgb(
        &fast.data,
        fast.meta.width,
        fast.meta.height,
        &fast.cfa_pattern,
        crate::sensor_sample::camera_wb_coeffs(fast.meta.wb_coeffs),
    );
    assert_eq!((quality.cpp, &quality.data), (3, &preview));
}

#[test]
fn a_raw_header_over_the_memory_budget_is_refused_before_decoding() {
    let mut bytes =
        std::fs::read(fixture_path("Pentax_K10D_12bit_12bit_compressed_3-2.pef")).unwrap();
    let width_entry = [0x01, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01];
    let at = bytes[..4096]
        .windows(width_entry.len())
        .position(|window| window == width_entry)
        .expect("ImageWidth entry");
    bytes[at + 8..at + 12].copy_from_slice(&0x8400_0000u32.to_be_bytes());
    let refused = super::decode_within(&bytes, Develop::Fast, Some(1 << 30));
    assert!(matches!(refused, Err(PipelineError::OverBudget(_))));
}

#[test]
fn a_heic_over_the_memory_budget_is_refused_whatever_its_crop() {
    use heifer_isobmff::boxes::HevcConfig;
    use heifer_isobmff::writer::{HeifWriter, ImageSpec};
    for crop in [None, Some((64, 64))] {
        let config = HevcConfig::new(1, 90, 1, 8, Vec::new());
        let mut writer = HeifWriter::new();
        let mut spec = ImageSpec::new(20_000, 20_000, config, &[]);
        spec.crop = crop;
        let photo = writer.add_image(&spec);
        writer.set_primary(photo);
        let refused = super::decode_within(&writer.finish(), Develop::Fast, Some(1 << 30));
        match refused {
            Err(PipelineError::OverBudget(message)) if message.contains("MiB of memory") => {}
            Err(e) => panic!("crop {crop:?}: refused with the wrong error: {e}"),
            Ok(_) => panic!("crop {crop:?}: decoded over the budget"),
        }
    }
}

#[test]
fn a_heic_whose_header_lies_about_its_size_stays_in_the_budget() {
    let rgb = vec![100u8; 512 * 512 * 3];
    let image = ImageRgb8 {
        rgb: &rgb,
        width: 512,
        height: 512,
    };
    let mut heic = crate::encode::encode_heic_rgb(image, 90, OutputColorSpace::SRgb, None).unwrap();
    let budget = Some(512 * 512 * 3);
    let size = [0, 0, 2, 0, 0, 0, 2, 0];
    let mut found = 0;
    for at in 0..heic.len() - 16 {
        if &heic[at..at + 4] == b"ispe" && heic[at + 8..at + 16] == size {
            heic[at + 8..at + 16].copy_from_slice(&[0, 0, 0, 8, 0, 0, 0, 8]);
            found += 1;
        }
    }
    assert!(found > 0);
    let refused = super::decode_within(&heic, Develop::Fast, budget);
    assert!(
        matches!(refused, Err(PipelineError::OverBudget(_))),
        "{:?}",
        refused.err()
    );
}
