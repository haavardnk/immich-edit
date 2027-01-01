use raw_pipeline::decode::HdrProbe;
use raw_pipeline::edits::{CropRect, Edits};
use raw_pipeline::frame::{BitDepth, OutputFormat, RawFrame, RenderOptions, RenderedImage};
use raw_pipeline::hdr::{GainPlane, SourceGain, SourceHdrKind};
use raw_pipeline::source::{self, SourceCoding};
use raw_pipeline::{cpu, decode};
use raw_pipeline_testkit::fixtures::fixture_path;
use raw_pipeline_testkit::gpu::renderer;
use raw_pipeline_testkit::render::rgb8_opts;

const IMAGEIO_GAIN_MAPS: [&str; 3] = [
    "imageio_gainmap.jpg",
    "imageio_gainmap.heic",
    "imageio_gainmap.avif",
];

const FIRST_READ: usize = 64 << 10;
const MOST_READ: usize = 1 << 20;

const PROBED_FILES: [&str; 20] = [
    "seine_sdr_gainmap_srgb.jpg",
    "pug.heic",
    "imageio_gainmap.jpg",
    "imageio_gainmap_rot.jpg",
    "imageio_gainmap.heic",
    "imageio_gainmap_rot.heic",
    "imageio_gainmap.avif",
    "imageio_hlg.heic",
    "imageio_pq.heic",
    "xiaomi.heic",
    "cat.hif",
    "paris_lightroom.jpg",
    "paris_icc_exif_xmp.avif",
    "paris_exif_xmp_icc_boxes.jxl",
    "paris_exif_xmp_icc_brob.jxl",
    "paris_icc_exif_xmp.png",
    "paris_exif_xmp_icc.tif",
    "paris_exif_xmp_icc.webp",
    "DJI_FC7303_16-9.dng",
    "Apple_iPhone_8_4-3.dng",
];

type Expected = (SourceHdrKind, f32, f32, Option<(u32, u32)>);

fn bytes(name: &str) -> Vec<u8> {
    std::fs::read(fixture_path(name)).unwrap()
}

fn decoded(name: &str) -> RawFrame {
    decode::decode(&bytes(name)).unwrap()
}

fn source_gain(label: &str, frame: &RawFrame) -> SourceGain {
    let Some(gain) = frame
        .meta
        .source_hdr
        .as_ref()
        .and_then(|s| s.gain.as_deref())
    else {
        panic!("{label}: no source gain");
    };
    gain.clone()
}

fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (sum, n) = values.fold((0.0, 0), |(s, n), v| (s + v, n + 1));
    sum / n.max(1) as f32
}

fn quadrants(width: u32, height: u32, at: impl Fn(usize, usize) -> f32) -> [f32; 4] {
    let (w, h) = (width as usize, height as usize);
    [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(qx, qy)| {
        mean(
            (qy * h / 2..(qy + 1) * h / 2)
                .flat_map(|y| (qx * w / 2..(qx + 1) * w / 2).map(move |x| (x, y)))
                .map(|(x, y)| at(x, y)),
        )
    })
}

fn hdr_opts() -> RenderOptions {
    RenderOptions {
        hdr: true,
        ..rgb8_opts(256)
    }
}

fn gain(label: &str, img: &RenderedImage) -> GainPlane {
    match img.hdr_gain.clone() {
        Some(gain) => gain,
        None => panic!("{label}: an hdr render carried no gain"),
    }
}

#[test]
fn hdr_files_report_their_kind_headroom_and_gain() {
    let cases: [(&str, Option<Expected>); 11] = [
        (
            "seine_sdr_gainmap_srgb.jpg",
            Some((SourceHdrKind::GainMap, 1.3, 1.3, Some((400, 300)))),
        ),
        (
            "pug.heic",
            Some((SourceHdrKind::GainMap, 1.75, 1.85, Some((2016, 1512)))),
        ),
        (
            "imageio_gainmap.jpg",
            Some((SourceHdrKind::GainMap, 2.0, 2.0, Some((48, 32)))),
        ),
        (
            "imageio_gainmap.heic",
            Some((SourceHdrKind::GainMap, 2.0, 2.0, Some((48, 32)))),
        ),
        (
            "imageio_gainmap.avif",
            Some((SourceHdrKind::GainMap, 2.0, 2.0, Some((48, 32)))),
        ),
        (
            "imageio_gainmap_rot.heic",
            Some((SourceHdrKind::GainMap, 2.0, 2.0, Some((32, 48)))),
        ),
        (
            "imageio_hlg.heic",
            Some((SourceHdrKind::Hlg, 1.7, 2.1, None)),
        ),
        ("imageio_pq.heic", Some((SourceHdrKind::Pq, 1.7, 2.1, None))),
        ("xiaomi.heic", None),
        ("cat.hif", None),
        ("paris_lightroom.jpg", None),
    ];
    for (name, expected) in cases {
        let source = decoded(name).meta.source_hdr;
        match (expected, source) {
            (None, None) => {}
            (Some((kind, low, high, dims)), Some(source)) => {
                assert_eq!(source.kind, kind, "{name}");
                assert!(
                    (low - 1e-3..=high + 1e-3).contains(&source.headroom_stops),
                    "{name}: headroom {}",
                    source.headroom_stops
                );
                let got = source.gain.as_ref().map(|g| (g.width, g.height));
                if let (Some(want), Some(got)) = (dims, got) {
                    assert!(got.0 <= want.0 && got.1 <= want.1, "{name}: gain {got:?}");
                    assert!(
                        got.0 * 4 >= want.0 && got.1 * 4 >= want.1,
                        "{name}: gain {got:?}"
                    );
                } else {
                    assert_eq!(dims.is_some(), got.is_some(), "{name}: gain {got:?}");
                }
            }
            (want, got) => panic!("{name}: expected {want:?}, decoded {got:?}"),
        }
    }
}

fn primary_only(jpeg: &[u8]) -> Vec<u8> {
    let next = jpeg
        .windows(4)
        .position(|w| w == [0xFF, 0xD9, 0xFF, 0xD8])
        .unwrap();
    jpeg[..next + 2].to_vec()
}

#[test]
fn a_gain_map_leaves_the_sdr_base_byte_identical() {
    for name in ["seine_sdr_gainmap_srgb.jpg", "imageio_gainmap.jpg"] {
        let full = decoded(name);
        let base = decode::decode(&primary_only(&bytes(name))).unwrap();
        assert!(
            base.meta.source_hdr.is_none(),
            "{name}: the stripped base kept a gain"
        );
        assert!(
            full.data == base.data,
            "{name}: the gain map changed the sdr base"
        );
    }
}

#[test]
fn gain_maps_match_imageio_where_it_puts_light_above_white() {
    for name in IMAGEIO_GAIN_MAPS {
        let gain = source_gain(name, &decoded(name));
        let at = |x: usize, y: usize| gain.log2[y * gain.width as usize + x].to_f32();
        let got = quadrants(gain.width, gain.height, at);
        let imageio = [1.02, 1.53, 1.03, 1.16];
        for (q, (ours, theirs)) in got.iter().zip(imageio).enumerate() {
            assert!((ours - theirs).abs() < 0.15, "{name} quadrant {q}: {got:?}");
        }
    }
    let turned = source_gain("rot", &decoded("imageio_gainmap_rot.heic"));
    let at = |x: usize, y: usize| turned.log2[y * turned.width as usize + x].to_f32();
    let got = quadrants(turned.width, turned.height, at);
    let imageio = [1.03, 1.02, 1.16, 1.53];
    for (q, (ours, theirs)) in got.iter().zip(imageio).enumerate() {
        assert!(
            (ours - theirs).abs() < 0.15,
            "rotated quadrant {q}: {got:?}"
        );
    }
}

/// `imageio_gainmap_rot.heic` with its photo mirrored instead of turned (`irot` and `imir` have the
/// same size), and a gain map that is not turned, as in the files of iPhones.
fn mirrored(axis: u8) -> Vec<u8> {
    let mut heic = bytes("imageio_gainmap_rot.heic");
    let turns: Vec<usize> = (0..heic.len() - 4)
        .filter(|&at| &heic[at..at + 4] == b"irot")
        .collect();
    let [photo, gain] = turns[..] else {
        panic!("expected two turns, found {turns:?}");
    };
    heic[photo..photo + 4].copy_from_slice(b"imir");
    heic[photo + 4] = axis;
    heic[gain + 4] = 0;
    heic
}

#[test]
fn a_gain_map_is_mirrored_with_its_photo() {
    let light = |frame: &RawFrame| {
        let at = |x: usize, y: usize| frame.data[(y * frame.meta.width + x) * 3 + 1];
        quadrants(frame.meta.width as u32, frame.meta.height as u32, at)
    };
    let gains = |frame: &RawFrame| {
        let gain = source_gain("mirrored", frame);
        let at = |x: usize, y: usize| gain.log2[y * gain.width as usize + x].to_f32();
        quadrants(gain.width, gain.height, at)
    };
    let upright = decoded("imageio_gainmap.heic");
    let cases = [
        ("top to bottom", 0, [2, 3, 0, 1]),
        ("left to right", 1, [1, 0, 3, 2]),
    ];
    for (name, axis, order) in cases {
        let frame = decode::decode(&mirrored(axis)).unwrap();
        for (what, got, from) in [
            ("photo", light(&frame), light(&upright)),
            ("gain", gains(&frame), gains(&upright)),
        ] {
            let expected = order.map(|q: usize| from[q]);
            let close = got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.1);
            assert!(close, "{name} {what}: {got:?}, expected {expected:?}");
        }
    }
}

#[test]
fn our_pq_exports_open_as_pq_hdr() {
    let frame = decoded("DJI_FC7303_16-9.dng");
    let mut edits = Edits::default();
    edits.hdr.enabled = Some(true);
    let formats = [
        OutputFormat::Avif { quality: 90 },
        OutputFormat::Heic { quality: 90 },
        OutputFormat::Jxl {
            bit_depth: BitDepth::Sixteen,
        },
    ];
    for output in formats {
        let opts = RenderOptions {
            max_edge: 256,
            hdr: true,
            output,
            ..Default::default()
        };
        let exported = cpu::render(&frame, &edits, &opts).unwrap();
        let reopened = decode::decode(&exported.bytes).unwrap();
        let Some(source) = reopened.meta.source_hdr else {
            panic!("{output:?}: the export reopened as sdr");
        };
        assert_eq!(source.kind, SourceHdrKind::Pq, "{output:?}");
        assert!(
            source.headroom_stops > 0.5,
            "{output:?}: {}",
            source.headroom_stops
        );
    }
}

#[test]
fn an_hdr_file_opens_with_hdr_on_and_follows_its_gain_map() {
    let frame = decoded("seine_sdr_gainmap_srgb.jpg");
    let file = source_gain("seine", &frame);
    let on = cpu::render(&frame, &Edits::default(), &hdr_opts()).unwrap();
    let plane = gain("seine", &on);
    let file_mean = mean(file.log2.iter().map(|v| v.to_f32()));
    let ours = mean(plane.log2.iter().map(|v| v.to_f32()));
    assert!(
        (ours - file_mean).abs() < 0.05,
        "followed {ours}, file {file_mean}"
    );
    assert_eq!(on.source_hdr.map(|s| s.kind), Some(SourceHdrKind::GainMap));
    let mut off = Edits::default();
    off.hdr.enabled = Some(false);
    assert!(
        cpu::render(&frame, &off, &hdr_opts())
            .unwrap()
            .hdr_gain
            .is_none()
    );
    let mut lowered = Edits::default();
    lowered.hdr.headroom_stops = Some(1.0);
    let low = gain(
        "lowered",
        &cpu::render(&frame, &lowered, &hdr_opts()).unwrap(),
    );
    let low_mean = mean(low.log2.iter().map(|v| v.to_f32()));
    assert!(
        (low_mean - file_mean / 1.3).abs() < 0.05,
        "lowered {low_mean}"
    );
}

#[test]
fn cpu_and_gpu_follow_the_file_gain_through_geometry_alike() {
    let gpu = renderer();
    let frame = decoded("imageio_gainmap_rot.heic");
    let mut edits = Edits::default();
    edits.geometry.rotate = 90;
    edits.geometry.crop = Some(CropRect {
        x: 0.1,
        y: 0.2,
        w: 0.7,
        h: 0.6,
    });
    let opts = hdr_opts();
    let [cpu, gpu] = [
        ("cpu", cpu::render(&frame, &edits, &opts).unwrap()),
        ("gpu", gpu.render(&frame, &edits, &opts).unwrap()),
    ]
    .map(|(label, img)| gain(label, &img));
    assert_eq!((cpu.width, cpu.height), (gpu.width, gpu.height));
    let diff = mean(
        cpu.log2
            .iter()
            .zip(&gpu.log2)
            .map(|(a, b)| (a.to_f32() - b.to_f32()).abs()),
    );
    assert!(
        diff < 0.03,
        "cpu and gpu gains differ by {diff} stops on average"
    );
    let spread = cpu.log2.iter().map(|v| v.to_f32()).fold(0f32, f32::max)
        - cpu.log2.iter().map(|v| v.to_f32()).fold(f32::MAX, f32::min);
    assert!(
        spread > 0.5,
        "the cropped gain lost its structure: {spread}"
    );
}

#[test]
fn a_portable_source_carries_the_file_gain_turned_like_its_pixels() {
    let gpu = renderer();
    let cpu = cpu::CpuRenderer::new();
    let frame = decoded("imageio_gainmap_rot.jpg");
    assert_ne!(frame.meta.orientation, (false, false, false));
    let mut edits = Edits::default();
    edits.geometry.rotate = 90;
    edits.geometry.crop = Some(CropRect {
        x: 0.1,
        y: 0.2,
        w: 0.7,
        h: 0.6,
    });
    let opts = hdr_opts();
    let direct = gain("direct", &gpu.render(&frame, &edits, &opts).unwrap());
    let sensor = edits.sensor_stage();
    let sources = [
        (
            "cpu",
            cpu.render_source(&frame, &sensor, &opts, None)
                .unwrap()
                .image,
        ),
        (
            "gpu",
            gpu.render_source(&frame, &sensor, &opts, None)
                .unwrap()
                .image,
        ),
    ];
    for (label, image) in sources {
        let bytes = source::encode(&image, SourceCoding::Framed).unwrap();
        let linear = gpu.upload_source(&source::decode(&bytes).unwrap()).unwrap();
        let carried = gain(label, &gpu.render(&linear, &edits, &opts).unwrap());
        assert_eq!(
            (carried.width, carried.height),
            (direct.width, direct.height),
            "{label}"
        );
        let diff = mean(
            carried
                .log2
                .iter()
                .zip(&direct.log2)
                .map(|(a, b)| (a.to_f32() - b.to_f32()).abs()),
        );
        assert!(
            diff < 0.05,
            "{label}: the carried gain differs by {diff} stops"
        );
    }
}

#[test]
fn pq_and_hlg_files_take_the_profile_tone_curve_and_lift_above_it() {
    for name in ["imageio_pq.heic", "imageio_hlg.heic"] {
        let frame = decoded(name);
        let mut flat = Edits::default();
        flat.color.dcp.mode = raw_pipeline::edits::DcpMode::Flat;
        let toned = cpu::render(&frame, &Edits::default(), &rgb8_opts(256)).unwrap();
        let plain = cpu::render(&frame, &flat, &rgb8_opts(256)).unwrap();
        assert!(
            toned.bytes != plain.bytes,
            "{name}: the tone curve did not apply"
        );
        let lifted = gain(
            name,
            &cpu::render(&frame, &Edits::default(), &hdr_opts()).unwrap(),
        );
        let peak = lifted.log2.iter().map(|v| v.to_f32()).fold(0f32, f32::max);
        assert!(peak > 1.0, "{name}: peak gain {peak}");
    }
}

fn probed(label: &str, file: &[u8]) -> (Option<SourceHdrKind>, usize) {
    let mut read = FIRST_READ.min(file.len());
    loop {
        match decode::probe_hdr(&file[..read]) {
            HdrProbe::Hdr(kind) => return (Some(kind), read),
            HdrProbe::Sdr => return (None, read),
            HdrProbe::Short(_) if read == file.len() => return (None, read),
            HdrProbe::Short(needed) => {
                assert!(needed > read, "{label}: asked for {needed} after {read}");
                read = needed.min(file.len());
            }
        }
    }
}

fn pq_exports() -> Vec<(String, Vec<u8>)> {
    let frame = decoded("DJI_FC7303_16-9.dng");
    let mut edits = Edits::default();
    edits.hdr.enabled = Some(true);
    [
        OutputFormat::Avif { quality: 90 },
        OutputFormat::Heic { quality: 90 },
        OutputFormat::Jxl {
            bit_depth: BitDepth::Sixteen,
        },
    ]
    .into_iter()
    .map(|output| {
        let opts = RenderOptions {
            max_edge: 256,
            hdr: true,
            output,
            ..Default::default()
        };
        let bytes = cpu::render(&frame, &edits, &opts).unwrap().bytes;
        (format!("{output:?}"), bytes)
    })
    .collect()
}

#[test]
fn the_header_probe_finds_what_the_decoder_finds() {
    let files = PROBED_FILES
        .iter()
        .map(|name| (name.to_string(), bytes(name)))
        .chain(pq_exports());
    for (label, file) in files {
        let decoded = decode::decode(&file)
            .unwrap()
            .meta
            .source_hdr
            .map(|s| s.kind);
        let (found, read) = probed(&label, &file);
        assert_eq!(found, decoded, "{label}");
        assert!(read <= MOST_READ, "{label}: read {read} bytes");
    }
}

#[test]
fn the_header_probe_asks_for_more_until_the_header_is_whole() {
    for name in [
        "imageio_gainmap.jpg",
        "pug.heic",
        "paris_exif_xmp_icc_boxes.jxl",
    ] {
        let file = bytes(name);
        let (found, read) = probed(name, &file);
        let mut head = 16;
        let mut asked = 0;
        let probe = loop {
            match decode::probe_hdr(&file[..head.min(file.len())]) {
                HdrProbe::Short(needed) if head < file.len() => {
                    asked += 1;
                    head = needed;
                }
                probe => break probe,
            }
        };
        assert!(asked > 0, "{name}");
        let from_small = match probe {
            HdrProbe::Hdr(kind) => Some(kind),
            _ => None,
        };
        assert_eq!(from_small, found, "{name}: first read {read}");
    }
}
