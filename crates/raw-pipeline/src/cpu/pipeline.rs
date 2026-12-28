mod ops;
mod output;
mod sensor_lookup;
mod source;
mod working_set;

use crate::cancel::{self, CancelToken};
use crate::cpu::renderer::{self, CpuRenderer};
use crate::cpu::{demosaic, dng_warp, transform};
use crate::edits::Edits;
use crate::finish::{FinalImage, FinalPixels, encode, final_stage, has_final_stage};
use crate::frame::{BitDepth, RawFrame, RenderOptions, RenderedImage};
use crate::hdr::{GainPlane, HdrGain, SourceHdr};
use crate::ops::LinearImage;
use crate::ops::capture_sharpen::CaptureSigma;
use crate::ops::curves::CurveLuts;
use crate::ops::{OpContext, OpScratch, RenderContext};
use crate::sensor_sample::camera_wb_coeffs;
use crate::tile::TilingReport;
use crate::timing::{self, StageClock};
use ops::{OpInputs, OpRange, run_pipeline_ops_inner};
use output::{FinishOptions, finish_output, resolve_lut};
use sensor_lookup::SensorLookup;
use std::sync::Arc;

pub use ops::{run_output_ops, run_pipeline_ops, run_sensor_ops};
pub(crate) use source::render_source;

pub fn render(
    frame: &RawFrame,
    edits: &Edits,
    options: &RenderOptions,
) -> crate::PipelineResult<RenderedImage> {
    render_with_cancel(frame, edits, options, None)
}

pub fn render_with_cancel(
    frame: &RawFrame,
    edits: &Edits,
    options: &RenderOptions,
    cancel: Option<&CancelToken>,
) -> crate::PipelineResult<RenderedImage> {
    render_cached(frame, edits, options, cancel, None)
}

pub fn estimate_render(
    frame: &RawFrame,
    edits: &Edits,
    options: &RenderOptions,
) -> crate::PipelineResult<u64> {
    let prep = prepare(frame, edits, options)?;
    Ok(working_set::render(frame, &prep, options, None))
}

pub fn estimate_source(
    frame: &RawFrame,
    edits: &Edits,
    options: &RenderOptions,
) -> crate::PipelineResult<u64> {
    let prep = prepare(frame, edits, options)?;
    Ok(working_set::source(frame, &prep, options, None))
}

pub(super) struct Prepared {
    pub edits: Edits,
    pub ctx: OpContext,
    setup: crate::dcp::setup::DcpSetup,
    out_dims: (u32, u32),
    preview_ratio: Option<f32>,
    exact_preview: Option<(u32, u32)>,
    block: Option<usize>,
    denoise: Option<(
        Arc<crate::ai_denoise::DenoisePlane>,
        crate::ai_denoise::DenoiseMix,
    )>,
}

impl Prepared {
    pub(super) fn preview_dims(&self, (w, h): (usize, usize)) -> Option<(u32, u32)> {
        let block_scale = self.block.unwrap_or(1) as f32;
        self.preview_ratio.and_then(|ratio| {
            crate::geom::preview_target(
                (w as u32, h as u32),
                ratio / block_scale,
                self.exact_preview,
            )
        })
    }

    fn op_inputs<'a>(&'a self, options: &'a RenderOptions) -> OpInputs<'a> {
        OpInputs {
            ctx: &self.ctx,
            edits: &self.edits,
            rasters: &options.rasters,
        }
    }
}

struct SceneOutput {
    image: LinearImage,
    sharpen_delta: Option<LinearImage>,
    oriented: (usize, usize),
}

pub(super) fn prepare(
    frame: &RawFrame,
    edits: &Edits,
    options: &RenderOptions,
) -> crate::PipelineResult<Prepared> {
    let mut edits = edits.clamped();
    edits.detail.sharpen_amount = Some(edits.detail.sharpen_amount_for(frame.meta.is_raw));
    edits.geometry.crop = crate::geom::compose_roi(edits.geometry.crop, options.roi);

    let src_dims = (frame.meta.width as u32, frame.meta.height as u32);
    let out_dims =
        crate::geom::display_out_dims(frame.meta.orientation, &edits, src_dims, options.max_edge);
    let preview_ratio = crate::geom::preview_ratio(
        frame.meta.orientation,
        &edits,
        src_dims,
        options.max_edge,
        options.quality,
    );
    let block = crate::geom::superpixel_block(frame, options, preview_ratio);
    let block_scale = block.unwrap_or(1) as f32;
    let denoise = crate::ai_denoise::active_plane(frame, &edits, options)?
        .map(|(plane, mix)| (plane.clone(), mix));

    let setup = crate::dcp::setup::resolve(&frame.meta, &edits, options.dcp.as_deref());
    let ctx = OpContext {
        render: RenderContext {
            wb_coeffs: frame.meta.wb_coeffs,
            cam_to_srgb: setup.cam_to_srgb,
            file_gain: setup.file_gain,
            is_raw: frame.meta.is_raw,
            capture_sigma: frame
                .meta
                .capture_sigma
                .map(|s| CaptureSigma::on_grid(s, &edits, block_scale)),
            preview_mode: options.preview_mode.clone(),
            roi: options.roi,
            white: setup.white.clone(),
            dcp: setup.resolved.clone(),
            output_scale: crate::geom::output_scale(
                frame.meta.orientation,
                &edits,
                src_dims,
                out_dims,
            ),
        },
        scratch: OpScratch::default(),
    };
    let exact_preview =
        crate::geom::exact_preview_dims(frame.meta.orientation, &edits, src_dims, options.max_edge)
            .filter(|_| options.roi.is_none())
            .map(|(w, h)| {
                if frame.meta.orientation.0 {
                    (h, w)
                } else {
                    (w, h)
                }
            });
    Ok(Prepared {
        edits,
        ctx,
        setup,
        out_dims,
        preview_ratio,
        exact_preview,
        block,
        denoise,
    })
}

type OrientedSensor = (LinearImage, (usize, usize), Option<(u32, u32)>);

fn oriented_sensor(
    frame: &RawFrame,
    prep: &Prepared,
    clock: &StageClock,
    cancel: Option<&CancelToken>,
) -> crate::PipelineResult<OrientedSensor> {
    let (rgb, sensor_w, sensor_h) = clock.time(timing::DEMOSAIC, || match prep.block {
        Some(block) => (
            demosaic::superpixel(
                &frame.data,
                frame.meta.width,
                frame.meta.height,
                &frame.cfa_pattern,
                block,
            ),
            frame.meta.width / block,
            frame.meta.height / block,
        ),
        None => (full_demosaic(frame), frame.meta.width, frame.meta.height),
    });

    let mut sensor_image = LinearImage::new(rgb, sensor_w, sensor_h);
    if let Some((plane, mix)) = &prep.denoise {
        clock.time(timing::AI_DENOISE, || {
            crate::ai_denoise::blend(
                &mut sensor_image.rgb,
                sensor_w,
                plane,
                prep.block.unwrap_or(1),
                *mix,
            )
        });
        cancel::check(cancel)?;
    }
    clock.time(timing::LENS, || {
        if let Some(warp) = frame.embedded_lens.warp() {
            dng_warp::apply_dng_warp(&mut sensor_image, warp);
        }
        run_sensor_ops(&mut sensor_image, &prep.edits, cancel)
    })?;
    cancel::check(cancel)?;
    let (rgb, w, h) = transform::apply_orientation(
        sensor_image.rgb,
        sensor_image.width,
        sensor_image.height,
        frame.meta.orientation,
    );

    Ok((
        LinearImage::new(rgb, w, h),
        oriented_frame_dims(frame),
        prep.preview_dims((w, h)),
    ))
}

pub(super) fn oriented_frame_dims(frame: &RawFrame) -> (usize, usize) {
    if frame.meta.orientation.0 {
        (frame.meta.height, frame.meta.width)
    } else {
        (frame.meta.width, frame.meta.height)
    }
}

pub(crate) fn render_cached(
    frame: &RawFrame,
    edits: &Edits,
    options: &RenderOptions,
    cancel: Option<&CancelToken>,
    renderer: Option<&CpuRenderer>,
) -> crate::PipelineResult<RenderedImage> {
    let prep = prepare(frame, edits, options)?;
    let lookup = renderer
        .filter(|_| renderer::sensor_cacheable(options))
        .map(|renderer| SensorLookup::new(renderer, frame, &prep, options));
    let cached = lookup.as_ref().and_then(SensorLookup::dims);
    let _admitted = renderer
        .map(|renderer| renderer.admit(working_set::render(frame, &prep, options, cached), cancel))
        .transpose()?;
    let clock = StageClock::default();
    let Some(lookup) = lookup else {
        let (mut image, oriented, preview_dims) = oriented_sensor(frame, &prep, &clock, cancel)?;
        let sharpen_delta = run_pipeline_ops_inner(
            &mut image,
            prep.op_inputs(options),
            OpRange::All,
            preview_dims,
            &clock,
            cancel,
        )?;
        let scene = SceneOutput {
            image,
            sharpen_delta,
            oriented,
        };
        return finish_render(frame, &prep, options, scene, clock, cancel);
    };
    let stage = lookup.stage(&clock, cancel)?;
    let mut image = LinearImage::new(stage.rgb.clone(), stage.width, stage.height);
    let sharpen_delta = run_pipeline_ops_inner(
        &mut image,
        prep.op_inputs(options),
        OpRange::FromBoundary,
        None,
        &clock,
        cancel,
    )?;
    let scene = SceneOutput {
        image,
        sharpen_delta,
        oriented: (stage.oriented_w, stage.oriented_h),
    };
    finish_render(frame, &prep, options, scene, clock, cancel)
}

pub(crate) fn full_demosaic(frame: &RawFrame) -> Vec<f32> {
    if frame.cpp != 1 || frame.cfa_pattern.is_empty() {
        return frame.data.clone();
    }
    demosaic::mosaic_to_rgb(
        &frame.data,
        frame.meta.width,
        frame.meta.height,
        &frame.cfa_pattern,
        camera_wb_coeffs(frame.meta.wb_coeffs),
    )
}

fn finish_render(
    frame: &RawFrame,
    prep: &Prepared,
    options: &RenderOptions,
    scene: SceneOutput,
    clock: StageClock,
    cancel: Option<&CancelToken>,
) -> crate::PipelineResult<RenderedImage> {
    let SceneOutput {
        image,
        sharpen_delta,
        oriented: (oriented_w, oriented_h),
    } = scene;
    let edits = &prep.edits;
    let ctx = &prep.ctx;
    let out_dims = prep.out_dims;

    cancel::check(cancel)?;
    let (rgb, w, h) = clock.time(timing::RESAMPLE, || {
        transform::resize_owned_to(image.rgb, image.width, image.height, out_dims.0, out_dims.1)
    });

    let mut out_image = LinearImage::new(rgb, w, h);
    let display_ready = matches!(
        options.preview_mode,
        crate::frame::PreviewMode::MaskWeight { .. }
    );
    if !display_ready {
        let out_ctx;
        let ctx: &OpContext = match sharpen_delta {
            Some(d) => {
                out_ctx = OpContext {
                    render: ctx.render.clone(),
                    scratch: OpScratch {
                        shadows: None,
                        sharpen_delta: Some(crate::ops::SharpenDeltaMap {
                            width: d.width,
                            height: d.height,
                            values: Arc::new(d.rgb.iter().step_by(3).copied().collect()),
                        }),
                    },
                };
                &out_ctx
            }
            None => ctx,
        };
        clock.time(timing::OUTPUT, || {
            run_output_ops(&mut out_image, ctx, edits, cancel)
        })?;
    }
    let rgb = out_image.rgb;
    let w = out_image.width;
    let h = out_image.height;

    let want_16bit = options.display_bit_depth() == BitDepth::Sixteen;
    cancel::check(cancel)?;
    let hdr_gain =
        HdrGain::for_render(edits, options, ctx.render.dcp.as_deref(), &frame.meta).map(|gain| {
            clock.time(timing::HDR_GAIN, || {
                GainPlane::followed(
                    gain.log2_plane(&rgb),
                    (w as u32, h as u32),
                    &frame.meta,
                    edits,
                )
            })
        });
    let lut_resolved = resolve_lut(edits, options)?;
    let lut_ref = lut_resolved.as_ref().map(|(l, a)| (l.as_ref(), *a));
    let curves =
        (!edits.basic.curves.is_identity()).then(|| CurveLuts::from_edits(&edits.basic.curves));
    let dcp_finish = ctx.render.dcp.as_ref().map(|d| {
        (
            d.look_table.as_deref(),
            d.tone_curve.as_deref(),
            &d.to_pp,
            &d.from_pp,
        )
    });
    let (rgb_u8, rgb_u16, histograms) = clock.time(timing::FINISH, || {
        finish_output(
            rgb,
            w,
            h,
            FinishOptions {
                want_16bit,
                display_ready,
                lut: lut_ref,
                curves: curves.as_ref(),
                dcp_finish,
                color_space: options.finish_color_space(),
                store_space: options.output_color_space,
                gamut_warn: options.gamut_warn,
                clip_warn: options.clip_warn,
                histogram: options.histogram,
            },
        )
    });
    cancel::check(cancel)?;
    let (histogram, linear_histogram) = match histograms {
        Some(h) => (Some(h.display), Some(h.linear)),
        None => (None, None),
    };

    let scopes = options.scopes.then(|| {
        clock.time(timing::SCOPES, || match &hdr_gain {
            Some(plane) => crate::scopes::ScopeGrids::with_hdr(
                crate::frame::Pixels::Rgb8(&rgb_u8),
                (w, h),
                options.output_color_space.spec().transfer,
                plane,
            ),
            None => crate::scopes::ScopeGrids::from_rgb_u8(&rgb_u8, w, h),
        })
    });

    let hdr_histogram = hdr_gain.as_ref().filter(|_| options.histogram).map(|gain| {
        crate::hdr::range::hdr_histogram(
            crate::frame::Pixels::Rgb8(&rgb_u8),
            options.output_color_space.spec().transfer,
            gain,
        )
    });

    let pixels = match rgb_u16 {
        Some(rgb16) if want_16bit => FinalPixels::Rgb16(rgb16),
        _ => FinalPixels::Rgb8(rgb_u8),
    };
    let rendered = FinalImage {
        pixels,
        width: w as u32,
        height: h as u32,
    };
    let (final_image, hdr_gain) = if has_final_stage(rendered.width, rendered.height, options) {
        clock.time(timing::EXPORT_FINISH, || {
            final_stage(rendered, hdr_gain, options)
        })?
    } else {
        (rendered, hdr_gain)
    };

    let (exif, metadata_warnings) = crate::encode::embedded(
        options.metadata.as_ref(),
        &options.output,
        options.exif_srgb(hdr_gain.as_ref()),
        (final_image.width, final_image.height),
    );
    let bytes = clock.time(timing::ENCODE, || {
        encode(&final_image, options, exif.as_ref(), hdr_gain.as_ref())
    })?;

    Ok(RenderedImage {
        bytes,
        histogram,
        linear_histogram,
        scopes,
        hdr_gain,
        hdr_histogram,
        width: final_image.width,
        height: final_image.height,
        source_w: oriented_w as u32,
        source_h: oriented_h as u32,
        renderer: "cpu".into(),
        is_raw: frame.meta.is_raw,
        source_hdr: frame.meta.source_hdr.as_ref().map(SourceHdr::info),
        timings: clock.finish(),
        tiling: TilingReport::SINGLE_PASS,
        metadata_warnings,
    })
}
