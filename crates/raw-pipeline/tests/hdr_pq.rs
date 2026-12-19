use half::f16;
use libheif_rs::{
    ColorPrimaries, ColorSpace, HeifContext, LibHeif, RgbChroma, TransferCharacteristics,
};
use moxcms::{CicpColorPrimaries, ColorProfile, TransferCharacteristics as IccTransfer};
use raw_pipeline::edits::Edits;
use raw_pipeline::encode::pq::{SDR_WHITE_NITS, encode_pq, pq_decode, pq_encode, pq_rec2020};
use raw_pipeline::frame::{BitDepth, OutputColorSpace, OutputFormat, RenderOptions};
use raw_pipeline::hdr::GainPlane;
use raw_pipeline::{cpu, decode};
use raw_pipeline_testkit::fixtures::fixture_path;
use raw_pipeline_testkit::gpu::renderer;

const WIDTH: u32 = 64;
const HEIGHT: u32 = 32;
const LIFT_STOPS: f32 = 2.0;
const SPACE: OutputColorSpace = OutputColorSpace::DisplayP3;
const ORANGE: [u16; 3] = [60_000, 30_000, 8_000];
const ORANGE_ROWS: u32 = 24;

fn white_with_lifted_right_half() -> (Vec<u16>, GainPlane) {
    let rgb = (0..HEIGHT)
        .flat_map(|y| {
            (0..WIDTH).map(move |_| {
                if y < ORANGE_ROWS {
                    [u16::MAX; 3]
                } else {
                    ORANGE
                }
            })
        })
        .flatten()
        .collect();
    let log2 = (0..HEIGHT)
        .flat_map(|_| (0..WIDTH).map(|x| if x < WIDTH / 2 { 0.0 } else { LIFT_STOPS }))
        .map(f16::from_f32)
        .collect();
    let gain = GainPlane {
        width: WIDTH,
        height: HEIGHT,
        log2,
        headroom_stops: LIFT_STOPS,
    };
    (rgb, gain)
}

fn encoded(format: &OutputFormat) -> Vec<u8> {
    let (rgb, gain) = white_with_lifted_right_half();
    encode_pq(&rgb, (WIDTH, HEIGHT), format, SPACE, None, &gain)
        .unwrap_or_else(|e| panic!("{format:?}: {e}"))
}

fn check_levels(label: &str, signal_at: impl Fn(u32, u32) -> [f32; 3]) {
    let probes = [
        (8, 12, SDR_WHITE_NITS),
        (56, 12, SDR_WHITE_NITS * LIFT_STOPS.exp2()),
    ];
    for (x, y, want) in probes {
        let got = pq_decode(signal_at(x, y)[1]);
        if (got - want).abs() > want * 0.01 {
            panic!("{label}: ({x}, {y}) decodes to {got} cd/m², want {want}");
        }
    }
    let flat = GainPlane {
        width: 1,
        height: 1,
        log2: vec![f16::ZERO],
        headroom_stops: LIFT_STOPS,
    };
    let encoded = pq_rec2020(&ORANGE, &flat, SPACE);
    let want = [0, 1, 2].map(|c| pq_decode(f32::from(encoded[c]) / 65535.0));
    let got = signal_at(16, 28).map(pq_decode);
    let worst = got
        .iter()
        .zip(want)
        .map(|(g, w)| (g - w).abs())
        .fold(0.0f32, f32::max);
    if worst > SDR_WHITE_NITS * 0.02 {
        panic!("{label}: orange decodes to {got:?} cd/m², want {want:?}");
    }
}

struct Decoded {
    width: u32,
    signal: Vec<f32>,
}

impl Decoded {
    fn at(&self, x: u32, y: u32) -> [f32; 3] {
        let at = (y * self.width + x) as usize * 3;
        [0, 1, 2].map(|c| self.signal[at + c])
    }
}

fn decode_heif(label: &str, bytes: &[u8]) -> Decoded {
    let ctx = HeifContext::read_from_bytes(bytes).unwrap();
    let handle = ctx.primary_image_handle().unwrap();
    let nclx = handle
        .color_profile_nclx()
        .unwrap_or_else(|| panic!("{label}: no nclx"));
    let tags = (nclx.color_primaries(), nclx.transfer_characteristics());
    let want = (
        ColorPrimaries::ITU_R_BT_2020_2_and_2100_0,
        TransferCharacteristics::ITU_R_BT_2100_0_PQ,
    );
    if tags != want || handle.luma_bits_per_pixel() != 10 {
        panic!(
            "{label}: nclx {tags:?}, {} bits",
            handle.luma_bits_per_pixel()
        );
    }
    let image = LibHeif::new()
        .decode(&handle, ColorSpace::Rgb(RgbChroma::HdrRgbLe), None)
        .unwrap();
    let (width, height) = (handle.width(), handle.height());
    let plane = image.planes().interleaved.unwrap();
    let signal = plane
        .data
        .chunks(plane.stride)
        .take(height as usize)
        .flat_map(|row| row[..width as usize * 6].as_chunks::<2>().0.iter())
        .map(|b| f32::from(u16::from_le_bytes(*b)) / 1023.0)
        .collect();
    Decoded { width, signal }
}

fn decode_jxl(label: &str, bytes: &[u8], peak_nits: Option<f32>) -> Decoded {
    let decoder = jpegxl_rs::decoder_builder()
        .icc_profile(true)
        .build()
        .unwrap();
    let (meta, pixels) = decoder.decode_with::<u16>(bytes).unwrap();
    let icc = meta.icc_profile.as_deref().expect("jxl icc");
    let cicp = ColorProfile::new_from_slice(icc)
        .unwrap()
        .cicp
        .expect("jxl cicp");
    if cicp.color_primaries != CicpColorPrimaries::Bt2020
        || cicp.transfer_characteristics != IccTransfer::Smpte2084
        || peak_nits.is_some_and(|peak| meta.intensity_target != peak)
    {
        panic!("{label}: {cicp:?}, intensity {}", meta.intensity_target);
    }
    Decoded {
        width: meta.width,
        signal: pixels.iter().map(|&v| f32::from(v) / 65535.0).collect(),
    }
}

fn decode_pq(label: &str, format: &OutputFormat, bytes: &[u8], peak_nits: Option<f32>) -> Decoded {
    match format {
        OutputFormat::Jxl { .. } => decode_jxl(label, bytes, peak_nits),
        _ => decode_heif(label, bytes),
    }
}

const FORMATS: [OutputFormat; 3] = [
    OutputFormat::Avif { quality: 90 },
    OutputFormat::Heic { quality: 90 },
    OutputFormat::Jxl {
        bit_depth: BitDepth::Sixteen,
    },
];

#[test]
fn pq_exports_carry_rec2020_pq_and_sdr_white_at_203_nits() {
    let peak = SDR_WHITE_NITS * LIFT_STOPS.exp2();
    for format in &FORMATS {
        let label = format!("{format:?}");
        let decoded = decode_pq(&label, format, &encoded(format), Some(peak));
        check_levels(&label, |x, y| decoded.at(x, y));
    }
}

#[test]
fn pq_exports_render_alike_on_cpu_and_gpu() {
    let gpu = renderer();
    let bytes = std::fs::read(fixture_path("DJI_FC7303_16-9.dng")).unwrap();
    let frame = decode::decode(&bytes).unwrap();
    let mut edits = Edits::default();
    edits.hdr.enabled = Some(true);
    for format in &FORMATS {
        let opts = || RenderOptions {
            max_edge: 512,
            hdr: true,
            output: *format,
            ..Default::default()
        };
        let label = format!("{format:?}");
        let cpu = cpu::render(&frame, &edits, &opts()).unwrap();
        let gpu = gpu.render(&frame, &edits, &opts()).unwrap();
        let [cpu, gpu] = [("cpu", cpu), ("gpu", gpu)]
            .map(|(side, img)| decode_pq(&format!("{label} {side}"), format, &img.bytes, None));
        let mean = cpu
            .signal
            .iter()
            .zip(&gpu.signal)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
            / cpu.signal.len() as f32;
        let peak = gpu.signal.iter().copied().fold(0.0f32, f32::max);
        let white = pq_encode(SDR_WHITE_NITS);
        if cpu.signal.len() != gpu.signal.len() || mean > 0.005 || peak <= white {
            panic!("{label}: cpu/gpu mean |Δ| {mean}, peak {peak} against sdr white {white}");
        }
    }
}
