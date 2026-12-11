use moxcms::{ColorProfile, Layout, TransformOptions};
use raw_pipeline::CpuRenderer;
use raw_pipeline::decode;
use raw_pipeline::edits::Edits;
use raw_pipeline::frame::{
    BitDepth, OutputColorSpace, OutputFormat, PngCompression, RenderOptions,
};
use raw_pipeline::math::srgb_to_linear;
use raw_pipeline_testkit::color::{delta_e_2000, linear_rgb_to_lab, mean_and_p95};
use raw_pipeline_testkit::fixtures::fixture_path;

const FIXTURES: [&str; 2] = ["Canon_EOS_5D_3-2.cr2", "paris_lightroom.jpg"];

struct Png16 {
    pixels: Vec<f32>,
    icc: Option<Vec<u8>>,
}

fn render_png16(
    fixture: &str,
    edits: &Edits,
    space: OutputColorSpace,
    proof: Option<OutputColorSpace>,
) -> Png16 {
    let bytes = std::fs::read(fixture_path(fixture)).unwrap();
    let frame = decode::decode(&bytes).unwrap();
    let options = RenderOptions {
        max_edge: 384,
        output: OutputFormat::Png {
            bit_depth: BitDepth::Sixteen,
            compression: PngCompression::Fast,
        },
        output_color_space: space,
        proof_color_space: proof,
        ..Default::default()
    };
    let rendered = CpuRenderer::new().render(&frame, edits, &options).unwrap();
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
        let edits = Edits::default();
        let reference = render_png16(fixture, &edits, OutputColorSpace::SRgb, None);
        for space in OutputColorSpace::ALL {
            let converted = to_srgb_through_icc(&render_png16(fixture, &edits, space, None), space);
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

fn vivid() -> Edits {
    let mut edits = Edits::default();
    edits.basic.saturation = 40.0;
    edits.basic.vibrance = 30.0;
    edits
}

fn share_outside_srgb(p3: &Png16) -> f64 {
    let px = p3.pixels.as_chunks::<3>().0;
    let outside = px
        .iter()
        .map(|p| OutputColorSpace::DisplayP3.to_srgb_linear(p.map(srgb_to_linear)))
        .filter(|linear| linear.iter().any(|&v| v < -0.002))
        .count();
    outside as f64 / px.len() as f64
}

#[test]
fn an_srgb_proof_on_a_p3_screen_holds_srgb_colour() {
    let p3 = OutputColorSpace::DisplayP3;
    for fixture in FIXTURES {
        let edits = vivid();
        let export = render_png16(fixture, &edits, OutputColorSpace::SRgb, None);
        let proofed_png = render_png16(fixture, &edits, p3, Some(OutputColorSpace::SRgb));
        let proofed = to_srgb_through_icc(&proofed_png, p3);
        let unproofed_png = render_png16(fixture, &edits, p3, None);
        let deltas: Vec<f64> = export
            .pixels
            .as_chunks::<3>()
            .0
            .iter()
            .zip(proofed.as_chunks::<3>().0)
            .map(|(want, got)| delta_e_2000(lab(want), lab(&got.map(|v| v.clamp(0.0, 1.0)))))
            .collect();
        let (mean, p95) = mean_and_p95(deltas);
        let (inside, outside) = (
            share_outside_srgb(&proofed_png),
            share_outside_srgb(&unproofed_png),
        );
        eprintln!(
            "{fixture}: mean {mean:.3}, p95 {p95:.3}, outside sRGB {inside:.4} vs {outside:.4}"
        );
        assert!(mean < 0.1 && p95 < 0.2, "{fixture} mean {mean} p95 {p95}");
        assert!(
            inside < 0.0005,
            "{fixture} proofed share outside sRGB {inside}"
        );
        assert!(
            outside > 0.002,
            "{fixture} unproofed share outside sRGB {outside}"
        );
    }
}

#[test]
fn proofing_the_output_space_changes_nothing() {
    let edits = vivid();
    for space in OutputColorSpace::ALL {
        let plain = render_png16(FIXTURES[0], &edits, space, None);
        let proofed = render_png16(FIXTURES[0], &edits, space, Some(space));
        assert!(plain.pixels == proofed.pixels, "{space:?}");
    }
}
