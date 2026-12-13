use super::GpuRenderer;
use super::display::DisplayFrame;
use super::meta::MetaCounts;
use crate::PipelineResult;
use crate::edits::Edits;
use crate::encode::gain_map::attach_to_output;
use crate::encode::{encode_from_rgb16, encode_from_rgba8};
use crate::finish::{FinalImage, FinalPixels, encode, final_stage, has_final_stage};
use crate::frame::{RenderOptions, RenderedImage};
use crate::gpu::readback::{
    copy_texture_to_buffer, make_readback_buffer, make_readback_buffer_wide, read_r32float_as_f16,
    read_rgba8, read_rgba16uint_as_rgb,
};
use crate::gpu::timer::RenderTimings;
use crate::hdr::{GainPlane, headroom_stops};
use crate::tile::TilingReport;
use crate::timing;

pub(super) enum DisplayBuf {
    Rgba8(Vec<u8>),
    Rgb16(Vec<u16>),
}

impl GpuRenderer {
    pub(super) fn read_display<'a>(
        &'a self,
        frame: DisplayFrame<'a>,
        cancel: Option<&crate::cancel::CancelToken>,
    ) -> PipelineResult<ReadbackImage<'a>> {
        let DisplayFrame {
            mut encoder,
            targets,
            slot,
            gain,
            bins,
            dims,
            source_dims,
            atlases,
            timings,
            sharpen,
            scratch,
            retained,
        } = frame;
        let (out_w, out_h) = dims;
        let started = std::time::Instant::now();
        let p = &targets[0];
        let display_src = slot.texture(p);
        let wide = (display_src.format() == wgpu::TextureFormat::Rgba16Uint)
            .then(|| make_readback_buffer_wide(&self.ctx.device, "readback-16", out_w, out_h));
        let display_dst = wide.as_ref().unwrap_or(&p.readback);
        copy_texture_to_buffer(&mut encoder, display_src, display_dst, out_w, out_h);
        let gain_dst = gain.as_ref().map(|texture| {
            let buffer = make_readback_buffer(&self.ctx.device, out_w, out_h);
            copy_texture_to_buffer(&mut encoder, texture, &buffer, out_w, out_h);
            buffer
        });
        self.ctx.queue.submit(Some(encoder.finish()));
        drop((gain, sharpen, scratch, retained));

        let display = match display_src.format() {
            wgpu::TextureFormat::Rgba16Uint => DisplayBuf::Rgb16(read_rgba16uint_as_rgb(
                &self.ctx,
                display_dst,
                out_w,
                out_h,
                cancel,
            )?),
            _ => DisplayBuf::Rgba8(read_rgba8(&self.ctx, display_dst, out_w, out_h, cancel)?),
        };
        let gain = gain_dst
            .map(|buffer| read_r32float_as_f16(&self.ctx, &buffer, out_w, out_h, cancel))
            .transpose()?;
        let counts = self.read_meta_counts(p, bins, cancel)?;
        timings
            .clock()
            .add_wall(timing::READBACK, started.elapsed());
        let [preview_atlas, layer_atlas] = atlases;
        self.release_mask_atlas(preview_atlas);
        self.release_mask_atlas(layer_atlas);
        Ok(ReadbackImage {
            display,
            gain,
            counts,
            dims,
            source_dims,
            timings,
        })
    }
}

pub(super) struct TilePart<'a> {
    pub display: DisplayBuf,
    pub gain: Option<Vec<half::f16>>,
    pub counts: MetaCounts,
    pub source_dims: (u32, u32),
    pub timings: RenderTimings<'a>,
}

pub(super) struct ReadbackImage<'a> {
    display: DisplayBuf,
    gain: Option<Vec<half::f16>>,
    counts: MetaCounts,
    dims: (u32, u32),
    source_dims: (u32, u32),
    timings: RenderTimings<'a>,
}

impl<'a> ReadbackImage<'a> {
    pub(super) fn stitched(
        display: DisplayBuf,
        gain: Option<Vec<half::f16>>,
        counts: MetaCounts,
        dims: (u32, u32),
        source_dims: (u32, u32),
        timings: RenderTimings<'a>,
    ) -> Self {
        Self {
            display,
            gain,
            counts,
            dims,
            source_dims,
            timings,
        }
    }

    pub(super) fn into_tile(self) -> TilePart<'a> {
        TilePart {
            display: self.display,
            gain: self.gain,
            counts: self.counts,
            source_dims: self.source_dims,
            timings: self.timings,
        }
    }
}

impl ReadbackImage<'_> {
    pub(super) fn into_rendered(
        self,
        opts: &RenderOptions,
        edits: &Edits,
        is_raw: bool,
        tiling: TilingReport,
        cancel: Option<&crate::cancel::CancelToken>,
    ) -> PipelineResult<RenderedImage> {
        let ReadbackImage {
            display,
            gain,
            counts,
            dims: (out_w, out_h),
            source_dims,
            timings,
        } = self;
        let clock = timings.clock();
        let display = match display {
            DisplayBuf::Rgba8(mut rgba) if opts.gamut_warn || opts.clip_warn => {
                crate::warn::paint_rgba8(&mut rgba, opts.gamut_warn, opts.clip_warn);
                DisplayBuf::Rgba8(rgba)
            }
            other => other,
        };
        let (histogram, linear_histogram) = counts.histograms();
        let hdr_gain = gain.map(|log2| GainPlane {
            width: out_w,
            height: out_h,
            log2,
            headroom_stops: headroom_stops(edits),
        });
        let embedded = |size| {
            crate::encode::embedded(
                opts.metadata.as_ref(),
                &opts.output,
                opts.output_color_space,
                size,
            )
        };
        let (scopes, encoded) = if has_final_stage(out_w, out_h, opts) {
            let pixels = match display {
                DisplayBuf::Rgb16(rgb) => FinalPixels::Rgb16(rgb),
                DisplayBuf::Rgba8(rgba) => FinalPixels::Rgb8(
                    rgba.as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|px| [px[0], px[1], px[2]])
                        .collect(),
                ),
            };
            let rendered = FinalImage {
                pixels,
                width: out_w,
                height: out_h,
            };
            let (finished, gain) = clock.time(timing::EXPORT_FINISH, || {
                final_stage(rendered, hdr_gain, opts)
            })?;
            let (exif, warnings) = embedded((finished.width, finished.height));
            let bytes = clock.time(timing::ENCODE, || {
                encode(&finished, opts, exif.as_ref(), gain.as_ref())
            });
            (
                counts.scopes(clock),
                bytes.map(|b| (b, finished.width, finished.height, warnings, gain)),
            )
        } else {
            let (exif, warnings) = embedded((out_w, out_h));
            let (scopes, bytes) = rayon::join(
                || counts.scopes(clock),
                || {
                    clock.time(timing::ENCODE, || {
                        let bytes = match &display {
                            DisplayBuf::Rgb16(rgb) => encode_from_rgb16(
                                rgb,
                                out_w,
                                out_h,
                                &opts.output,
                                opts.output_color_space,
                                exif.as_ref(),
                            ),
                            DisplayBuf::Rgba8(rgba) => encode_from_rgba8(
                                rgba,
                                out_w,
                                out_h,
                                &opts.output,
                                opts.output_color_space,
                                exif.as_ref(),
                            ),
                        }?;
                        attach_to_output(bytes, (out_w, out_h), &opts.output, hdr_gain.as_ref())
                    })
                },
            );
            (scopes, bytes.map(|b| (b, out_w, out_h, warnings, hdr_gain)))
        };
        let (bytes, width, height, metadata_warnings, hdr_gain) = encoded?;
        Ok(RenderedImage {
            bytes,
            histogram,
            linear_histogram,
            scopes,
            hdr_gain,
            width,
            height,
            source_w: source_dims.0,
            source_h: source_dims.1,
            renderer: "gpu".into(),
            is_raw,
            timings: timings.finish(cancel),
            tiling,
            metadata_warnings,
        })
    }
}
