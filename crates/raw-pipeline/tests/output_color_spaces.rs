use moxcms::{ColorProfile, Layout, TransformOptions};
use raw_pipeline::CpuRenderer;
use raw_pipeline::decode;
use raw_pipeline::edits::Edits;
use raw_pipeline::frame::{
    BitDepth, OutputColorSpace, OutputFormat, PngCompression, RenderOptions,
};
use raw_pipeline_testkit::color::{delta_e_2000, linear_rgb_to_lab, mean_and_p95};
use raw_pipeline_testkit::fixtures::fixture_path;

const FIXTURES: [&str; 2] = ["Canon_EOS_5D_3-2.cr2", "paris_lightroom.jpg"];

struct Png16 {
    pixels: Vec<f32>,
    icc: Option<Vec<u8>>,
}

fn render_png16(fixture: &str, space: OutputColorSpace) -> Png16 {
    let bytes = std::fs::read(fixture_path(fixture)).unwrap();
    let frame = decode::decode(&bytes).unwrap();
    let options = RenderOptions {
        max_edge: 384,
        output: OutputFormat::Png {
            bit_depth: BitDepth::Sixteen,
            compression: PngCompression::Fast,
        },
        output_color_space: space,
        ..Default::default()
    };
    let rendered = CpuRenderer::new()
        .render(&frame, &Edits::default(), &options)
        .unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(rendered.bytes))
        .read_info()
        .unwrap();
    let icc = reader.info().icc_profile.as_ref().map(|icc| icc.to_vec());
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let pixels = buf[..info.buffer_size()]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f32::from(u16::from_be_bytes(*b)) / 65535.0)
        .collect();
    Png16 { pixels, icc }
}

fn to_srgb_through_icc(png: &Png16, space: OutputColorSpace) -> Vec<f32> {
    let icc = match space {
        OutputColorSpace::SRgb => space.icc_profile(),
        _ => png
            .icc
            .as_deref()
            .expect("wide-gamut export carries an ICC profile"),
    };
    let source = ColorProfile::new_from_slice(icc).unwrap();
    let transform = source
        .create_transform_f32(
            Layout::Rgb,
            &ColorProfile::new_srgb(),
            Layout::Rgb,
            TransformOptions {
                prefer_fixed_point: false,
                ..TransformOptions::default()
            },
        )
        .unwrap();
    let mut out = vec![0.0; png.pixels.len()];
    transform.transform(&png.pixels, &mut out).unwrap();
    out
}

fn lab(srgb: &[f32; 3]) -> [f64; 3] {
    linear_rgb_to_lab(srgb.map(|v| {
        let v = f64::from(v);
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }))
}

fn inside_srgb(px: &[f32; 3]) -> bool {
    px.iter().all(|&v| (0.002..=0.998).contains(&v))
}

#[test]
fn exports_read_back_as_the_srgb_export_through_their_icc() {
    for fixture in FIXTURES {
        let reference = render_png16(fixture, OutputColorSpace::SRgb);
        for space in OutputColorSpace::ALL {
            let converted = to_srgb_through_icc(&render_png16(fixture, space), space);
            let deltas: Vec<f64> = reference
                .pixels
                .as_chunks::<3>()
                .0
                .iter()
                .zip(converted.as_chunks::<3>().0)
                .filter(|(want, got)| inside_srgb(want) && inside_srgb(got))
                .map(|(want, got)| delta_e_2000(lab(want), lab(got)))
                .collect();
            let compared = deltas.len();
            let (mean, p95) = mean_and_p95(deltas);
            eprintln!("{fixture} {space:?}: {compared} px, mean {mean:.3}, p95 {p95:.3}");
            assert!(
                compared > 10_000,
                "{fixture} {space:?} compared {compared} px"
            );
            assert!(
                mean < 0.1 && p95 < 0.2,
                "{fixture} {space:?} mean {mean} p95 {p95}"
            );
        }
    }
}
