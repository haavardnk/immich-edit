use raw_pipeline::decode;
use raw_pipeline::edits::{BasicEdits, CropRect, Edits, GeometryEdits};
use raw_pipeline::frame::{
    Align, BitDepth, OutputColorSpace, OutputFormat, OutputSharpen, PngCompression, RenderOptions,
    RenderedImage, SharpenLevel, SharpenMedia, Watermark, WatermarkAnchor, WatermarkImage,
};
use raw_pipeline_testkit::color::luma;
use raw_pipeline_testkit::demosaic::XTRANS;
use raw_pipeline_testkit::fixtures::{any_fixture, fixture_path};
use raw_pipeline_testkit::frames::{ramp_frame, synthetic_bayer_frame, synthetic_frame};
use raw_pipeline_testkit::gpu::renderer;
use raw_pipeline_testkit::lut::{SHAPED_LUT_ID, TINT_LUT_ID, tint_luts};
use raw_pipeline_testkit::parity::{ParityLedger, require_same_dims};
use raw_pipeline_testkit::render::rgb8_opts;

fn mean_abs_laplacian(rgb: &[u8], w: usize, h: usize) -> f64 {
    if w < 3 || h < 3 {
        panic!("image too small for laplacian: {w}x{h}");
    }
    let px = rgb.as_chunks::<3>().0;
    let at = |x: usize, y: usize| luma(&px[y * w + x]);
    let sum: f64 = (1..h - 1)
        .flat_map(|y| (1..w - 1).map(move |x| (x, y)))
        .map(|(x, y)| {
            (4.0 * at(x, y) - at(x - 1, y) - at(x + 1, y) - at(x, y - 1) - at(x, y + 1)).abs()
        })
        .sum();
    sum / ((w - 2) * (h - 2)) as f64
}

fn warn_pixels(rgb: &[u8], color: [u8; 3]) -> Vec<usize> {
    rgb.as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, p)| p[0] == color[0] && p[1] == color[1] && p[2] == color[2])
        .map(|(i, _)| i)
        .collect()
}

fn ramp_red_u16(png: &[u8]) -> Vec<u16> {
    let frame = decode::decode(png).unwrap();
    frame
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|px| (px[0].clamp(0.0, 1.0) * 65535.0).round() as u16)
        .collect()
}

#[test]
fn gpu_16bit_output_keeps_more_than_8_bit_levels() {
    let renderer = renderer();
    let frame = ramp_frame(512, 8);
    let opts = RenderOptions {
        max_edge: 1024,
        output: OutputFormat::Png {
            bit_depth: BitDepth::Sixteen,
            compression: PngCompression::Fast,
        },
        ..Default::default()
    };
    let gpu = renderer.render(&frame, &Edits::default(), &opts).unwrap();
    let cpu = raw_pipeline::cpu::render(&frame, &Edits::default(), &opts).unwrap();
    require_same_dims("ramp16", &cpu, &gpu);

    let g = ramp_red_u16(&gpu.bytes);
    let c = ramp_red_u16(&cpu.bytes);
    let distinct: std::collections::BTreeSet<u16> = g.iter().copied().collect();
    if distinct.len() <= 256 {
        panic!(
            "gpu 16-bit ramp has only {} distinct levels; display path is 8-bit",
            distinct.len()
        );
    }
    let delta = g
        .iter()
        .zip(&c)
        .map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs())
        .max()
        .unwrap();
    if delta > 600 {
        panic!("gpu vs cpu 16-bit ramp differs by {delta} levels");
    }
}

#[test]
fn gpu_16bit_lut_pass_reads_and_writes_16_bit() {
    let renderer = renderer();
    let frame = ramp_frame(512, 8);
    let opts = RenderOptions {
        max_edge: 1024,
        output: OutputFormat::Png {
            bit_depth: BitDepth::Sixteen,
            compression: PngCompression::Fast,
        },
        luts: tint_luts(),
        ..Default::default()
    };
    let mut edits = Edits::default();
    edits.color.lut_3d.lut_id = Some(TINT_LUT_ID.to_string());
    edits.color.lut_3d.amount = 100.0;

    let gpu = renderer.render(&frame, &edits, &opts).unwrap();
    let plain = renderer.render(&frame, &Edits::default(), &opts).unwrap();
    if gpu.bytes == plain.bytes {
        panic!("lut pass did not run; test is vacuous");
    }
    let g = ramp_red_u16(&gpu.bytes);
    let distinct: std::collections::BTreeSet<u16> = g.iter().copied().collect();
    if distinct.len() <= 256 {
        panic!(
            "gpu 16-bit lut ramp has only {} distinct levels",
            distinct.len()
        );
    }
}

#[test]
fn gpu_lut_matches_cpu_across_a_ramp() {
    let renderer = renderer();
    let frame = ramp_frame(512, 8);
    for (lut_id, output_color_space) in [
        (TINT_LUT_ID, OutputColorSpace::SRgb),
        (SHAPED_LUT_ID, OutputColorSpace::SRgb),
        (TINT_LUT_ID, OutputColorSpace::DisplayP3),
        (TINT_LUT_ID, OutputColorSpace::AdobeRgb),
        (TINT_LUT_ID, OutputColorSpace::ProPhoto),
    ] {
        let opts = RenderOptions {
            max_edge: 1024,
            output: OutputFormat::Png {
                bit_depth: BitDepth::Sixteen,
                compression: PngCompression::Fast,
            },
            output_color_space,
            luts: tint_luts(),
            ..Default::default()
        };
        let mut edits = Edits::default();
        edits.color.lut_3d.lut_id = Some(lut_id.to_string());
        edits.color.lut_3d.amount = 100.0;
        let gpu = renderer.render(&frame, &edits, &opts).unwrap();
        let cpu = raw_pipeline::cpu::render(&frame, &edits, &opts).unwrap();
        require_same_dims(lut_id, &cpu, &gpu);
        let g = decode::decode(&gpu.bytes).unwrap().data;
        let c = decode::decode(&cpu.bytes).unwrap().data;
        let delta = g
            .iter()
            .zip(&c)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        if delta > 0.02 {
            panic!("{lut_id} {output_color_space:?}: gpu vs cpu lut ramp differs by {delta}");
        }
    }
}

#[test]
fn gpu_16bit_dcp_finish_writes_16_bit() {
    let renderer = renderer();
    let Some(path) = any_fixture() else {
        eprintln!("no fixture, skipping");
        return;
    };
    let bytes = std::fs::read(&path).unwrap();
    let frame = decode::decode(&bytes).unwrap();
    let opts = RenderOptions {
        max_edge: 512,
        output: OutputFormat::Png {
            bit_depth: BitDepth::Sixteen,
            compression: PngCompression::Fast,
        },
        ..Default::default()
    };
    let mut edits = Edits::default();
    edits.color.dcp.mode = raw_pipeline::edits::DcpMode::Flat;
    let with_dcp = renderer.render(&frame, &edits, &opts).unwrap();
    edits.color.dcp.mode = raw_pipeline::edits::DcpMode::Off;
    let without = renderer.render(&frame, &edits, &opts).unwrap();
    if with_dcp.bytes == without.bytes {
        panic!("dcp finish pass did not run; test is vacuous");
    }
    let g = ramp_red_u16(&with_dcp.bytes);
    let distinct: std::collections::BTreeSet<u16> = g.iter().copied().collect();
    if distinct.len() <= 256 {
        panic!(
            "gpu 16-bit dcp output has only {} distinct levels",
            distinct.len()
        );
    }
}

#[test]
fn gpu_demosaic_matches_cpu() {
    let renderer = renderer();
    let opts = rgb8_opts(96);

    let cases: &[(&str, usize, usize, [f32; 4])] = &[
        ("RGGB", 96, 64, [1.0; 4]),
        ("BGGR", 88, 60, [1.0; 4]),
        ("GRBG", 80, 56, [2.1, 1.0, 1.6, 1.0]),
        ("GBRG", 72, 52, [1.8, 1.0, 2.4, 1.0]),
    ];

    let mut ledger = ParityLedger::new("demosaic");
    for (cfa, w, h, wb) in cases {
        let mut frame = synthetic_bayer_frame(*w, *h, cfa);
        frame.meta.wb_coeffs = *wb;
        let cpu = raw_pipeline::cpu::render(&frame, &Edits::default(), &opts).unwrap();
        let gpu = renderer.render(&frame, &Edits::default(), &opts).unwrap();
        require_same_dims(cfa, &cpu, &gpu);
        ledger.check(cfa, &cpu.bytes, &gpu.bytes, 0.04);
    }
    ledger.finish();
}

#[test]
fn gpu_xtrans_matches_cpu() {
    let renderer = renderer();
    let opts = rgb8_opts(96);

    let cases: &[(usize, usize, [f32; 4])] = &[
        (96, 66, [1.0; 4]),
        (86, 58, [1.0; 4]),
        (90, 60, [2.1, 1.0, 1.6, 1.0]),
    ];

    let mut ledger = ParityLedger::new("xtrans");
    for (w, h, wb) in cases {
        let mut frame = synthetic_bayer_frame(*w, *h, XTRANS);
        frame.meta.wb_coeffs = *wb;
        let cpu = raw_pipeline::cpu::render(&frame, &Edits::default(), &opts).unwrap();
        let gpu = renderer.render(&frame, &Edits::default(), &opts).unwrap();
        let label = format!("{w}x{h}");
        require_same_dims(&label, &cpu, &gpu);
        ledger.check(&label, &cpu.bytes, &gpu.bytes, 0.05);
    }
    ledger.finish();
}

#[test]
fn gpu_xtrans_fixture_matches_cpu() {
    let renderer = renderer();
    let path = fixture_path("Fujifilm_X-T2_14bit_14bit_compressed_3-2.raf");
    let bytes = std::fs::read(&path).expect("committed fixture");
    let frame = decode::decode(&bytes).unwrap();
    let opts = rgb8_opts(4096);
    let cpu = raw_pipeline::cpu::render(&frame, &Edits::default(), &opts).unwrap();
    let gpu = renderer.render(&frame, &Edits::default(), &opts).unwrap();
    require_same_dims("fixture", &cpu, &gpu);
    let mut ledger = ParityLedger::new("xtrans");
    ledger.check("X-T2", &cpu.bytes, &gpu.bytes, 0.45);
    ledger.finish();
}

#[test]
fn gpu_previews_match_cpu_at_odd_output_sizes() {
    let renderer = renderer();
    let mut ledger = ParityLedger::new("odd_preview_sizes");
    for name in [
        "Nikon_D2H_12bit_12bit_compressed_Lossy_type_1_3-2.nef",
        "DJI_FC7303_16-9.dng",
    ] {
        let bytes = std::fs::read(fixture_path(name)).expect("committed fixture");
        let mut frame = decode::decode(&bytes).unwrap();
        for (turn, orientation) in [
            ("", (false, false, false)),
            (" portrait", (true, false, true)),
        ] {
            frame.meta.orientation = orientation;
            for (cut, crop) in [
                ("", None),
                (
                    " cropped",
                    Some(CropRect {
                        x: 0.1,
                        y: 0.2,
                        w: 0.7,
                        h: 0.55,
                    }),
                ),
            ] {
                let edits = Edits {
                    geometry: GeometryEdits {
                        crop,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                for edge in [383, 701, 1024] {
                    let opts = rgb8_opts(edge);
                    let cpu = raw_pipeline::cpu::render(&frame, &edits, &opts).unwrap();
                    let gpu = renderer.render(&frame, &edits, &opts).unwrap();
                    require_same_dims(name, &cpu, &gpu);
                    let label = format!("{name}{turn}{cut}@{edge}");
                    ledger.check(&label, &cpu.bytes, &gpu.bytes, 0.5);
                }
            }
        }
    }
    ledger.finish();
}

#[test]
fn gpu_enlarged_export_matches_cpu() {
    let renderer = renderer();
    let frame = synthetic_frame(96, 64);
    let edits = Edits {
        geometry: GeometryEdits {
            crop: Some(CropRect {
                x: 0.25,
                y: 0.25,
                w: 0.5,
                h: 0.5,
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    let opts = RenderOptions {
        max_edge: 240,
        enlarge: true,
        output: OutputFormat::Rgb8,
        quality: true,
        ..Default::default()
    };
    let cpu = raw_pipeline::cpu::render(&frame, &edits, &opts).unwrap();
    let gpu = renderer.render(&frame, &edits, &opts).unwrap();
    require_same_dims("enlarge", &cpu, &gpu);
    if (cpu.width, cpu.height) != (240, 160) {
        panic!(
            "enlarged crop is {}x{}, want 240x160",
            cpu.width, cpu.height
        );
    }
    let native = raw_pipeline::cpu::render(
        &frame,
        &edits,
        &RenderOptions {
            enlarge: false,
            ..rgb8_opts(240)
        },
    )
    .unwrap();
    if (native.width, native.height) != (48, 32) {
        panic!("crop without enlarge is {}x{}", native.width, native.height);
    }
    let mut ledger = ParityLedger::new("enlarge");
    ledger.check("2.5x", &cpu.bytes, &gpu.bytes, 0.05);
    ledger.finish();
}

#[test]
fn gpu_output_sharpened_export_matches_cpu() {
    let renderer = renderer();
    let frame = synthetic_frame(96, 64);
    let sharpen = OutputSharpen {
        media: SharpenMedia::Matte { ppi: 300 },
        level: SharpenLevel::High,
    };
    let opts = RenderOptions {
        output_sharpen: Some(sharpen),
        ..rgb8_opts(96)
    };
    let cpu = raw_pipeline::cpu::render(&frame, &Edits::default(), &opts).unwrap();
    let gpu = renderer.render(&frame, &Edits::default(), &opts).unwrap();
    require_same_dims("output sharpen", &cpu, &gpu);
    let plain_cpu = raw_pipeline::cpu::render(&frame, &Edits::default(), &rgb8_opts(96)).unwrap();
    let plain_gpu = renderer
        .render(&frame, &Edits::default(), &rgb8_opts(96))
        .unwrap();
    if plain_cpu.bytes == cpu.bytes {
        panic!("output sharpening left the export unchanged");
    }
    let mut ledger = ParityLedger::new("output sharpen");
    let plain = ledger.check("plain", &plain_cpu.bytes, &plain_gpu.bytes, 0.05);
    // One shared CPU unsharp mask (k = 1.6) runs on both readbacks; it can widen their gap by at most 1 + 2k.
    ledger.check("matte high", &cpu.bytes, &gpu.bytes, plain * 4.2 + 0.005);
    ledger.finish();
}

#[test]
fn gpu_watermarked_export_matches_cpu() {
    let renderer = renderer();
    let frame = synthetic_frame(96, 64);
    let rgba = (0..16 * 16)
        .flat_map(|i| [255, 32, 32, ((i % 16) * 17) as u8])
        .collect();
    let watermark = Watermark {
        image: std::sync::Arc::new(WatermarkImage {
            width: 16,
            height: 16,
            rgba,
        }),
        size: 0.5,
        opacity: 0.8,
        anchor: WatermarkAnchor {
            x: Align::End,
            y: Align::End,
        },
        inset: 0.05,
    };
    let opts = RenderOptions {
        watermark: Some(watermark),
        ..rgb8_opts(96)
    };
    let cpu = raw_pipeline::cpu::render(&frame, &Edits::default(), &opts).unwrap();
    let gpu = renderer.render(&frame, &Edits::default(), &opts).unwrap();
    require_same_dims("watermark", &cpu, &gpu);
    let plain_cpu = raw_pipeline::cpu::render(&frame, &Edits::default(), &rgb8_opts(96)).unwrap();
    let plain_gpu = renderer
        .render(&frame, &Edits::default(), &rgb8_opts(96))
        .unwrap();
    if plain_cpu.bytes == cpu.bytes {
        panic!("the watermark left the export unchanged");
    }
    let mut ledger = ParityLedger::new("watermark");
    let plain = ledger.check("plain", &plain_cpu.bytes, &plain_gpu.bytes, 0.05);
    // The composite is a convex blend towards the same mark on both readbacks, so it only narrows their gap.
    ledger.check("bottom right", &cpu.bytes, &gpu.bytes, plain + 0.002);
    ledger.finish();
}

#[test]
fn gpu_matches_cpu_for_clipping_warnings() {
    let renderer = renderer();
    let frame = synthetic_frame(96, 64);
    for (exposure, saturation, color) in [
        (3.0, 0.0, raw_pipeline::warn::HIGHLIGHT_WARN_RGB),
        (-14.0, 0.0, raw_pipeline::warn::SHADOW_WARN_RGB),
        (0.0, 100.0, raw_pipeline::warn::GAMUT_WARN_RGB),
    ] {
        let edits = Edits {
            basic: BasicEdits {
                exposure_ev: exposure,
                saturation,
                ..Default::default()
            },
            ..Default::default()
        };
        let opts = RenderOptions {
            max_edge: 96,
            output: OutputFormat::Rgb8,
            clip_warn: true,
            gamut_warn: true,
            ..Default::default()
        };
        let cpu = raw_pipeline::cpu::render(&frame, &edits, &opts).unwrap();
        let gpu = renderer.render(&frame, &edits, &opts).unwrap();
        let c = warn_pixels(&cpu.bytes, color);
        let g = warn_pixels(&gpu.bytes, color);
        if c.is_empty() {
            panic!("cpu produced no {color:?} warning pixels; test is vacuous");
        }
        let only_cpu = c.iter().filter(|i| !g.contains(i)).count();
        let only_gpu = g.iter().filter(|i| !c.contains(i)).count();
        let drift = (only_cpu + only_gpu) as f64 / c.len() as f64;
        eprintln!(
            "{color:?}: cpu={} gpu={} disagree={} ({drift:.4})",
            c.len(),
            g.len(),
            only_cpu + only_gpu
        );
        if drift > 0.01 {
            panic!("warning drift for {color:?}: {drift:.4} > 0.01");
        }
    }
}

#[test]
fn gpu_matches_cpu_for_gamut_warnings_against_the_proof_space() {
    let renderer = renderer();
    let frame = synthetic_frame(96, 64);
    let edits = Edits {
        basic: BasicEdits {
            saturation: 100.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let warned = |proof: OutputColorSpace| {
        let opts = RenderOptions {
            max_edge: 96,
            output: OutputFormat::Rgb8,
            output_color_space: OutputColorSpace::DisplayP3,
            proof_color_space: Some(proof),
            gamut_warn: true,
            ..Default::default()
        };
        let cpu = raw_pipeline::cpu::render(&frame, &edits, &opts).unwrap();
        let gpu = renderer.render(&frame, &edits, &opts).unwrap();
        let color = raw_pipeline::warn::GAMUT_WARN_RGB;
        (
            warn_pixels(&cpu.bytes, color),
            warn_pixels(&gpu.bytes, color),
        )
    };
    let (srgb_cpu, srgb_gpu) = warned(OutputColorSpace::SRgb);
    let (wide_cpu, wide_gpu) = warned(OutputColorSpace::ProPhoto);
    for (label, c, g) in [
        ("srgb", &srgb_cpu, &srgb_gpu),
        ("prophoto", &wide_cpu, &wide_gpu),
    ] {
        let disagree = c.iter().filter(|i| !g.contains(i)).count()
            + g.iter().filter(|i| !c.contains(i)).count();
        eprintln!(
            "{label}: cpu={} gpu={} disagree={disagree}",
            c.len(),
            g.len()
        );
        assert!(
            disagree as f64 <= 0.01 * c.len().max(1) as f64,
            "{label} warning drift {disagree} of {}",
            c.len()
        );
    }
    assert!(
        srgb_cpu.len() > 2 * wide_cpu.len().max(1),
        "an sRGB proof warns {} px, ProPhoto {} px",
        srgb_cpu.len(),
        wide_cpu.len()
    );
}

fn black_edge(img: &RenderedImage) -> Option<&'static str> {
    let (w, h) = (img.width as usize, img.height as usize);
    let px = img.bytes.as_chunks::<3>().0;
    let mean = |idx: &[usize]| {
        let sum: u32 = idx.iter().flat_map(|&i| px[i]).map(u32::from).sum();
        sum as f64 / (idx.len() * 3) as f64
    };
    [
        ("top", (0..w).collect::<Vec<_>>()),
        ("bottom", ((h - 1) * w..h * w).collect()),
        ("left", (0..h).map(|y| y * w).collect()),
        ("right", (0..h).map(|y| y * w + w - 1).collect()),
    ]
    .into_iter()
    .find(|(_, idx)| mean(idx) < 2.0)
    .map(|(edge, _)| edge)
}

#[test]
fn crops_on_the_frame_edge_keep_their_edge_pixels() {
    let renderer = renderer();
    let bytes = std::fs::read(fixture_path("Canon_EOS_5D_3-2.cr2")).expect("committed fixture");
    let frame = decode::decode(&bytes).unwrap();
    let opts = rgb8_opts(512);
    for (label, w, h) in [("full width", 1.0, 0.5), ("top left", 0.5, 0.5)] {
        let edits = Edits {
            geometry: GeometryEdits {
                crop: Some(CropRect {
                    x: 0.0,
                    y: 0.0,
                    w,
                    h,
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let cpu = raw_pipeline::cpu::render(&frame, &edits, &opts).unwrap();
        let gpu = renderer.render(&frame, &edits, &opts).unwrap();
        for (renderer, img) in [("cpu", &cpu), ("gpu", &gpu)] {
            if let Some(edge) = black_edge(img) {
                panic!("{renderer} {label} crop: the {edge} edge is black");
            }
        }
    }
}

#[test]
fn gpu_downscale_preserves_detail_like_cpu() {
    let renderer = renderer();
    let Some(path) = any_fixture() else {
        eprintln!("no fixture, skipping");
        return;
    };
    let bytes = std::fs::read(&path).unwrap();
    let frame = decode::decode(&bytes).unwrap();
    let opts = rgb8_opts(512);

    let cases: &[(&str, Edits)] = &[
        ("full", Edits::default()),
        (
            "crop50",
            Edits {
                geometry: GeometryEdits {
                    crop: Some(CropRect {
                        x: 0.25,
                        y: 0.25,
                        w: 0.5,
                        h: 0.5,
                    }),
                    ..Default::default()
                },
                ..Default::default()
            },
        ),
        (
            "crop50-origin",
            Edits {
                geometry: GeometryEdits {
                    crop: Some(CropRect {
                        x: 0.0,
                        y: 0.0,
                        w: 0.5,
                        h: 0.5,
                    }),
                    ..Default::default()
                },
                ..Default::default()
            },
        ),
        (
            "crop-full-width",
            Edits {
                geometry: GeometryEdits {
                    crop: Some(CropRect {
                        x: 0.0,
                        y: 0.0,
                        w: 1.0,
                        h: 0.5,
                    }),
                    ..Default::default()
                },
                ..Default::default()
            },
        ),
        (
            "rotate90+crop",
            Edits {
                geometry: GeometryEdits {
                    rotate: 90,
                    crop: Some(CropRect {
                        x: 0.3,
                        y: 0.1,
                        w: 0.45,
                        h: 0.6,
                    }),
                    ..Default::default()
                },
                ..Default::default()
            },
        ),
    ];

    let mut failed: Vec<String> = Vec::new();
    for (label, edits) in cases {
        let cpu = raw_pipeline::cpu::render(&frame, edits, &opts).unwrap();
        let gpu = renderer.render(&frame, edits, &opts).unwrap();
        require_same_dims(label, &cpu, &gpu);
        let w = cpu.width as usize;
        let h = cpu.height as usize;
        let cpu_detail = mean_abs_laplacian(&cpu.bytes, w, h);
        let gpu_detail = mean_abs_laplacian(&gpu.bytes, w, h);
        let ratio = gpu_detail / cpu_detail;
        eprintln!(
            "PARITY detail/{label} {w}x{h} cpu={cpu_detail:.3} gpu={gpu_detail:.3} ratio={ratio:.3}"
        );
        if !(0.95..=1.05).contains(&ratio) {
            failed.push(format!("{label}: {ratio:.3}"));
        }
    }
    if !failed.is_empty() {
        panic!(
            "gpu/cpu detail ratio outside 0.95..1.05: {}",
            failed.join("; ")
        );
    }
}
