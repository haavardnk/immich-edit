use std::sync::Arc;

use raw_pipeline::dcp::{DcpProfile, HsvEncoding, HueSatMap, ToneCurve};
use raw_pipeline::edits::{CropRect, DcpMode, Edits};
use raw_pipeline::frame::{
    Align, BitDepth, JpegSubsampling, OutputFormat, OutputSharpen, PngCompression, RawFrame,
    RenderOptions, RenderedImage, SharpenLevel, SharpenMedia, Watermark, WatermarkAnchor,
    WatermarkImage,
};
use raw_pipeline::hdr::GainPlane;
use raw_pipeline::hdr::range::{HDR_HISTOGRAM_BINS, RANGE_BANDS, RANGE_LIMIT};
use raw_pipeline::{GpuRenderer, cpu, decode};
use raw_pipeline_testkit::fixtures::fixture_path;
use raw_pipeline_testkit::gpu::renderer;
use raw_pipeline_testkit::render::rgb8_opts;

const UNCLIPPED: [&str; 3] = [
    "Canon_EOS_R6_3-2.cr3",
    "Fujifilm_X-T2_14bit_14bit_compressed_3-2.raf",
    "Panasonic_DMC-LX7_1-1.rw2",
];
const CLIPPED: [&str; 5] = [
    "DJI_FC7303_16-9.dng",
    "Fujifilm_FinePix_S5000_4-3.raf",
    "LG_Nexus_5X_4-3.dng",
    "Leica_M8_8bit_8bit_uncompressed_3-2.dng",
    "Nikon_D2H_12bit_12bit_compressed_Lossy_type_1_3-2.nef",
];

fn decoded(name: &str) -> RawFrame {
    let bytes = std::fs::read(fixture_path(name)).unwrap();
    decode::decode(&bytes).unwrap()
}

fn hdr_on(edits: &Edits, headroom_stops: f64) -> Edits {
    let mut out = edits.clone();
    out.hdr.enabled = Some(true);
    out.hdr.headroom_stops = Some(headroom_stops);
    out
}

fn asked(opts: RenderOptions) -> RenderOptions {
    RenderOptions { hdr: true, ..opts }
}

fn output(format: &str) -> RenderOptions {
    match format {
        "png16" => RenderOptions {
            max_edge: 512,
            output: OutputFormat::Png {
                bit_depth: BitDepth::Sixteen,
                compression: PngCompression::Fast,
            },
            ..Default::default()
        },
        _ => rgb8_opts(512),
    }
}

fn look_profile() -> DcpProfile {
    let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let forward = [
        [0.9642 * 0.5, 0.9642 * 0.3, 0.9642 * 0.2],
        [0.4, 0.35, 0.25],
        [0.8249 * 0.1, 0.8249 * 0.3, 0.8249 * 0.6],
    ];
    let look = HueSatMap {
        hue_div: 6,
        sat_div: 4,
        val_div: 1,
        encoding: HsvEncoding::Linear,
        data: vec![[12.0, 1.15, 1.1]; 24],
    };
    let tone = [
        [0.0, 0.0],
        [0.25, 0.18],
        [0.5, 0.52],
        [0.75, 0.84],
        [1.0, 1.0],
    ];
    DcpProfile {
        name: None,
        copyright: None,
        unique_camera_model: None,
        calibration_illuminant1: 21,
        calibration_illuminant2: None,
        color_matrix1: identity,
        color_matrix2: None,
        forward_matrix1: Some(forward),
        forward_matrix2: None,
        huesatmap1: None,
        huesatmap2: None,
        look_table: Some(Arc::new(look)),
        tone_curve: Some(Arc::new(ToneCurve::new(tone.to_vec()))),
        baseline_exposure_offset: 0.0,
        default_black_render: 0,
        embed_policy: 0,
    }
}

fn looks() -> Vec<(&'static str, Edits, Option<Arc<DcpProfile>>)> {
    let mut lifted = Edits::default();
    lifted.basic.exposure_ev = 1.0;
    let mut flat = lifted.clone();
    flat.color.dcp.mode = DcpMode::Flat;
    let mut profile = lifted.clone();
    profile.color.dcp.mode = DcpMode::Profile;
    profile.color.dcp.profile_id = Some("look".into());
    let mut graded = lifted.clone();
    graded.effects.vignette_amount = -40.0;
    graded.basic.curves.composite.points[1].y = 0.75;
    vec![
        ("default", lifted, None),
        ("flat", flat, None),
        ("look table", profile, Some(Arc::new(look_profile()))),
        ("vignette and curves", graded, None),
    ]
}

fn renders(
    gpu: &GpuRenderer,
    frame: &RawFrame,
    edits: &Edits,
    opts: &RenderOptions,
) -> [(&'static str, RenderedImage); 2] {
    let render = |label: &'static str, out: Result<RenderedImage, _>| match out {
        Ok(img) => (label, img),
        Err(e) => panic!("{label} render failed: {e}"),
    };
    [
        render("cpu", cpu::render(frame, edits, opts)),
        render("gpu", gpu.render(frame, edits, opts)),
    ]
}

fn plane(label: &str, img: &RenderedImage) -> GainPlane {
    let Some(gain) = img.hdr_gain.clone() else {
        panic!("{label}: an hdr render carried no gain");
    };
    let texels = gain.width as usize * gain.height as usize;
    if (gain.width, gain.height) != (img.width, img.height) || gain.log2.len() != texels {
        panic!(
            "{label}: gain {}x{} on a {}x{} image",
            gain.width, gain.height, img.width, img.height
        );
    }
    gain
}

#[test]
fn hdr_leaves_the_sdr_render_byte_identical() {
    let gpu = renderer();
    for name in [UNCLIPPED[0], CLIPPED[0]] {
        let frame = decoded(name);
        for (look, edits, dcp) in looks() {
            for format in ["rgb8", "png16"] {
                let opts = || RenderOptions {
                    dcp: dcp.clone(),
                    ..output(format)
                };
                let label = format!("{name} {look} {format}");
                let off = renders(&gpu, &frame, &edits, &opts());
                let unasked = renders(&gpu, &frame, &hdr_on(&edits, 2.0), &opts());
                let on = renders(&gpu, &frame, &hdr_on(&edits, 2.0), &asked(opts()));
                for ((side, off), ((_, unasked), (_, on))) in
                    off.iter().zip(unasked.iter().zip(&on))
                {
                    if off.bytes != on.bytes || off.bytes != unasked.bytes {
                        panic!("{label} {side}: hdr changed the sdr render");
                    }
                    if off.hdr_gain.is_some() || unasked.hdr_gain.is_some() {
                        panic!("{label} {side}: a gain came back unasked");
                    }
                    plane(&format!("{label} {side}"), on);
                }
            }
        }
    }
}

fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle)
}

fn rgb(label: &str, jpeg: &[u8]) -> Vec<u8> {
    match turbojpeg::decompress(jpeg, turbojpeg::PixelFormat::RGB) {
        Ok(img) => img.pixels,
        Err(e) => panic!("{label}: jpeg does not decode: {e}"),
    }
}

#[test]
fn hdr_jpeg_carries_a_gain_map_over_the_same_base() {
    let gpu = renderer();
    let frame = decoded(CLIPPED[0]);
    let mut cropped = Edits::default();
    cropped.geometry.crop = Some(CropRect {
        x: 0.25,
        y: 0.25,
        w: 0.25,
        h: 0.25,
    });
    let jpeg = OutputFormat::Jpeg {
        quality: 90,
        subsampling: JpegSubsampling::Chroma444,
    };
    let fit = || RenderOptions {
        max_edge: 512,
        output: jpeg,
        ..Default::default()
    };
    let finished = || RenderOptions {
        max_edge: 1600,
        enlarge: true,
        output: jpeg,
        output_sharpen: Some(OutputSharpen {
            media: SharpenMedia::Screen,
            level: SharpenLevel::Standard,
        }),
        watermark: Some(Watermark {
            image: Arc::new(WatermarkImage {
                width: 64,
                height: 32,
                rgba: [255, 255, 255, 200].repeat(64 * 32),
            }),
            size: 0.2,
            opacity: 1.0,
            anchor: WatermarkAnchor {
                x: Align::End,
                y: Align::End,
            },
            inset: 0.05,
        }),
        ..Default::default()
    };
    let cases: [(&str, Edits, &dyn Fn() -> RenderOptions); 2] = [
        ("fit", Edits::default(), &fit),
        ("enlarged and watermarked", cropped, &finished),
    ];
    for (case, edits, opts) in cases {
        let off = renders(&gpu, &frame, &edits, &opts());
        let on = renders(&gpu, &frame, &hdr_on(&edits, 2.0), &asked(opts()));
        for ((side, off), (_, on)) in off.iter().zip(&on) {
            let label = format!("{case} {side}");
            let gain_map = [b"MPF\0".as_slice(), b"urn:iso:std:iso:ts:21496:-1"];
            if gain_map.iter().any(|tag| contains(&off.bytes, tag)) {
                panic!("{label}: an sdr jpeg carries gain map metadata");
            }
            if !gain_map.iter().all(|tag| contains(&on.bytes, tag)) {
                panic!("{label}: the hdr jpeg has no gain map");
            }
            if rgb(side, &off.bytes) != rgb(side, &on.bytes) {
                panic!("{label}: the hdr jpeg base differs from the sdr jpeg");
            }
            if case != "fit" && on.width.max(on.height) != 1600 {
                panic!("{label}: not enlarged, {}x{}", on.width, on.height);
            }
            plane(&label, on);
        }
    }
}

#[test]
fn the_range_view_paints_stops_on_a_plain_jpeg_with_an_hdr_histogram() {
    let gpu = renderer();
    let frame = decoded(CLIPPED[0]);
    let mut lifted = Edits::default();
    lifted.basic.exposure_ev = 1.0;
    let edits = hdr_on(&lifted, 2.0);
    let opts = |hdr_range| RenderOptions {
        max_edge: 512,
        output: OutputFormat::Jpeg {
            quality: 95,
            subsampling: JpegSubsampling::Chroma444,
        },
        hdr: true,
        hdr_range,
        histogram: true,
        ..Default::default()
    };
    let painted = renders(&gpu, &frame, &edits, &opts(true));
    let shown = renders(&gpu, &frame, &edits, &opts(false));
    let colours: Vec<[u8; 3]> = RANGE_BANDS.iter().copied().chain([RANGE_LIMIT]).collect();
    let near = |px: &[u8; 3], c: &[u8; 3]| px.iter().zip(c).all(|(a, b)| a.abs_diff(*b) <= 12);
    let mut decoded = Vec::new();
    for ((side, img), (_, shown)) in painted.iter().zip(&shown) {
        if contains(&img.bytes, b"MPF\0") {
            panic!("{side}: the range view carries a gain map");
        }
        let pixels = rgb(side, &img.bytes);
        let banded = pixels
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|px| colours.iter().any(|c| near(px, c)))
            .count();
        if banded == 0 {
            panic!("{side}: no pixel took a band colour");
        }
        let Some(hist) = &img.hdr_histogram else {
            panic!("{side}: the range view sent no hdr histogram");
        };
        if hist.bins.len() != HDR_HISTOGRAM_BINS || hist.headroom_stops != 2.0 {
            panic!(
                "{side}: hdr histogram {} bins at {}",
                hist.bins.len(),
                hist.headroom_stops
            );
        }
        if shown.hdr_histogram.as_ref() != Some(hist) {
            panic!("{side}: painting changed the hdr histogram");
        }
        decoded.push((pixels, hist.bins.iter().sum::<u32>()));
    }
    let [(cpu, cpu_above), (gpu_px, gpu_above)] = [&decoded[0], &decoded[1]].map(|d| d.clone());
    let differ = cpu
        .as_chunks::<3>()
        .0
        .iter()
        .zip(gpu_px.as_chunks::<3>().0)
        .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 24))
        .count();
    let total = cpu.len() / 3;
    if differ * 100 > total {
        panic!("{differ} of {total} painted pixels differ between cpu and gpu");
    }
    if cpu_above.abs_diff(gpu_above) * 50 > cpu_above.max(1) {
        panic!("pixels above white: cpu {cpu_above}, gpu {gpu_above}");
    }
}

#[test]
fn gpu_gain_matches_cpu() {
    let gpu = renderer();
    let mut worst = (0.0f64, String::new());
    for name in UNCLIPPED.iter().chain(&CLIPPED) {
        let frame = decoded(name);
        for (look, edits, dcp) in looks() {
            let opts = RenderOptions {
                dcp,
                ..asked(rgb8_opts(512))
            };
            let label = format!("{name} {look}");
            let [(_, cpu_img), (_, gpu_img)] = renders(&gpu, &frame, &hdr_on(&edits, 3.0), &opts);
            let cpu_gain = plane(&label, &cpu_img);
            let gpu_gain = plane(&label, &gpu_img);
            if (cpu_gain.headroom_stops, gpu_gain.headroom_stops) != (3.0, 3.0) {
                panic!(
                    "{label}: planes carry +{} and +{} for a +3 limit",
                    cpu_gain.headroom_stops, gpu_gain.headroom_stops
                );
            }
            let deltas: Vec<f64> = cpu_gain
                .log2
                .iter()
                .zip(&gpu_gain.log2)
                .filter(|(a, b)| a.to_f32() > 0.0 || b.to_f32() > 0.0)
                .map(|(a, b)| (a.to_f64() - b.to_f64()).abs())
                .collect();
            if deltas.len() < 10 {
                panic!("{label}: only {} texels lifted", deltas.len());
            }
            let mean = deltas.iter().sum::<f64>() / deltas.len() as f64;
            eprintln!(
                "HDR_GAIN {label}: mean |Δlog2| {mean:.5} over {} lifted texels",
                deltas.len()
            );
            if mean > worst.0 {
                worst = (mean, label);
            }
        }
    }
    if worst.0 > 0.01 {
        panic!(
            "{}: gpu gain is {:.4} stops off the cpu on average",
            worst.1, worst.0
        );
    }
}

#[test]
fn sensor_clip_lands_near_the_hdr_limit() {
    for headroom in [2.0, 4.0] {
        for name in CLIPPED {
            let frame = decoded(name);
            let img = cpu::render(
                &frame,
                &hdr_on(&Edits::default(), headroom),
                &asked(rgb8_opts(512)),
            )
            .unwrap();
            let peak = plane(name, &img)
                .log2
                .iter()
                .map(|v| v.to_f64())
                .fold(0.0, f64::max);
            eprintln!("HDR_PEAK {name} +{headroom}: {peak:.3}");
            if !(headroom - 1.5..=headroom).contains(&peak) {
                panic!("{name}: clipped highlights peak at +{peak:.2} for a +{headroom} limit");
            }
        }
    }
    for name in UNCLIPPED {
        let frame = decoded(name);
        let img = cpu::render(
            &frame,
            &hdr_on(&Edits::default(), 2.0),
            &asked(rgb8_opts(512)),
        )
        .unwrap();
        let peak = plane(name, &img)
            .log2
            .iter()
            .map(|v| v.to_f64())
            .fold(0.0, f64::max);
        eprintln!("HDR_PEAK {name} unclipped: {peak:.3}");
        if peak > 0.5 {
            panic!("{name}: a photo with no light above white gained +{peak:.2}");
        }
    }
}
