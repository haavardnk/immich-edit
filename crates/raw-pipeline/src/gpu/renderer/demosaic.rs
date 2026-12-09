use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Texture};

use crate::cpu::demosaic::{MARKESTEIJN_BORDER, MarkesteijnStencils, RCD_BORDER, parse_xtrans};
use crate::frame::RawFrame;
use crate::gpu::dispatch::{bind_group, buf, dispatch_2d, tex};
use crate::gpu::helpers::{RcdParams, XtransParams, cfa_to_indices, mip_count, xtrans_to_indices};
use crate::gpu::limits::check_storage_buffer;
use crate::gpu::texture::{mip_view, texture_2d};
use crate::sensor_sample::camera_wb_coeffs;
use crate::tile::Rect;
use crate::{PipelineError, PipelineResult};

use super::GpuRenderer;
use super::upload::{SENSOR_USAGE, mosaic_buffer};

const R32: u64 = 4;
const RGBA32: u64 = 16;
const RCD: DemosaicPad = DemosaicPad {
    border: RCD_BORDER as u32,
    texel_bytes: 5 * R32,
    widest_texel: R32,
};
const MARKESTEIJN: DemosaicPad = DemosaicPad {
    border: MARKESTEIJN_BORDER as u32,
    texel_bytes: R32 + 4 * RGBA32 + R32,
    widest_texel: RGBA32,
};

#[derive(Clone, Copy)]
pub(super) struct DemosaicPad {
    pub border: u32,
    pub texel_bytes: u64,
    pub widest_texel: u64,
}

impl DemosaicPad {
    pub(super) fn of(frame: &RawFrame) -> Self {
        match parse_xtrans(&frame.cfa_pattern) {
            Some(_) => MARKESTEIJN,
            None => RCD,
        }
    }

    pub(super) fn texels(self, (w, h): (u32, u32)) -> u64 {
        u64::from(w + 2 * self.border) * u64::from(h + 2 * self.border)
    }
}

impl GpuRenderer {
    pub(super) fn mosaic_to_texture(
        &self,
        frame: &RawFrame,
        data: &[f32],
        rect: Rect,
    ) -> PipelineResult<Texture> {
        let (w, h) = rect.dims();
        let _span = tracing::debug_span!("gpu.demosaic", w, h).entered();
        if frame.cpp != 1 {
            return Err(PipelineError::Unsupported(
                "gpu demosaic requires a single-plane mosaic".into(),
            ));
        }
        match parse_xtrans(&frame.cfa_pattern) {
            Some(pattern) => self.markesteijn_to_texture(
                &pattern,
                camera_wb_coeffs(frame.meta.wb_coeffs),
                data,
                rect,
            ),
            None => self.rcd_to_texture(frame, data, rect),
        }
    }

    fn rcd_to_texture(
        &self,
        frame: &RawFrame,
        data: &[f32],
        rect: Rect,
    ) -> PipelineResult<Texture> {
        let (w, h) = rect.dims();
        if frame.cfa_pattern.len() != 4 {
            return Err(PipelineError::Unsupported(format!(
                "gpu demosaic requires a 2x2 or 6x6 CFA pattern, got '{}'",
                frame.cfa_pattern
            )));
        }
        let device = &self.ctx.device;
        let queue = &self.ctx.queue;
        let uniform_buf = self.uniform(
            &RcdParams {
                size: [w, h],
                _pad: [0, 0],
                cfa: cfa_to_indices(&frame.cfa_pattern),
                gains: camera_wb_coeffs(frame.meta.wb_coeffs),
                _pad_end: 0.0,
            },
            "rcd-uniform",
        );
        let raw_buf = mosaic_buffer(device, queue, "raw-storage", data)?;
        let border = RCD.border;
        let padded = (w + 2 * border, h + 2 * border);
        let plane_bytes = RCD.texels((w, h)) * RCD.widest_texel;
        check_storage_buffer(&device.limits(), "rcd plane", plane_bytes)?;
        let planes = ["rcd-cfa", "rcd-vh", "rcd-pq", "rcd-green", "rcd-chroma"].map(|label| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: plane_bytes,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        });
        let texture = texture_2d(
            device,
            "linear-cached",
            self.ctx.linear_format,
            (w, h),
            mip_count(w, h),
            SENSOR_USAGE,
        );
        let view = mip_view(&texture, 0);
        let rcd = &self.passes.sensor_stage.demosaic.rcd;
        let bind = bind_group(
            device,
            "rcd-bg",
            &rcd.layout,
            &[
                uniform_buf.as_entire_binding(),
                buf(&raw_buf),
                buf(&planes[0]),
                buf(&planes[1]),
                buf(&planes[2]),
                buf(&planes[3]),
                buf(&planes[4]),
                tex(&view),
            ],
        );
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("rcd-enc"),
        });
        let [pad, directions, green, chroma, output] = &rcd.stages;
        for stage in [pad, directions, green, chroma] {
            dispatch_2d(
                &mut encoder,
                "rcd-pass",
                stage,
                &bind,
                padded.0.div_ceil(16),
                padded.1.div_ceil(16),
            );
        }
        dispatch_2d(
            &mut encoder,
            "rcd-output",
            output,
            &bind,
            w.div_ceil(16),
            h.div_ceil(16),
        );
        self.encode_mipgen(&mut encoder, &texture, w, h);
        queue.submit(Some(encoder.finish()));
        Ok(texture)
    }

    fn markesteijn_to_texture(
        &self,
        pattern: &[u8; 36],
        gains: [f32; 3],
        data: &[f32],
        rect: Rect,
    ) -> PipelineResult<Texture> {
        let (w, h) = rect.dims();
        let device = &self.ctx.device;
        let queue = &self.ctx.queue;
        let uniform_buf = self.uniform(
            &XtransParams {
                size: [w, h],
                _pad: [0, 0],
                pattern: xtrans_to_indices(pattern),
                gains,
                _pad_end: 0.0,
            },
            "markesteijn-uniform",
        );
        let raw_buf = mosaic_buffer(device, queue, "markesteijn-raw", data)?;
        let table = MarkesteijnStencils::new(pattern).gpu_table();
        let taps_buf = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("markesteijn-taps"),
            contents: bytemuck::cast_slice(&table),
            usage: BufferUsages::STORAGE,
        });
        let border = MARKESTEIJN.border;
        let padded = (w + 2 * border, h + 2 * border);
        let texels = MARKESTEIJN.texels((w, h));
        check_storage_buffer(
            &device.limits(),
            "markesteijn plane",
            texels * MARKESTEIJN.widest_texel,
        )?;
        let plane = |label: &str, bytes: u64| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: texels * bytes,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        let planes = [
            plane("markesteijn-cfa", R32),
            plane("markesteijn-green", RGBA32),
            plane("markesteijn-red", RGBA32),
            plane("markesteijn-blue", RGBA32),
            plane("markesteijn-drv", RGBA32),
            plane("markesteijn-homo", R32),
        ];
        let texture = texture_2d(
            device,
            "linear-cached",
            self.ctx.linear_format,
            (w, h),
            mip_count(w, h),
            SENSOR_USAGE,
        );
        let view = mip_view(&texture, 0);
        let markesteijn = &self.passes.sensor_stage.demosaic.markesteijn;
        let bind = bind_group(
            device,
            "markesteijn-bg",
            &markesteijn.layout,
            &[
                uniform_buf.as_entire_binding(),
                buf(&raw_buf),
                buf(&taps_buf),
                buf(&planes[0]),
                buf(&planes[1]),
                buf(&planes[2]),
                buf(&planes[3]),
                buf(&planes[4]),
                buf(&planes[5]),
                tex(&view),
            ],
        );
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("markesteijn-enc"),
        });
        let [stages @ .., output] = &markesteijn.stages;
        for stage in stages {
            dispatch_2d(
                &mut encoder,
                "markesteijn-pass",
                stage,
                &bind,
                padded.0.div_ceil(16),
                padded.1.div_ceil(16),
            );
        }
        dispatch_2d(
            &mut encoder,
            "markesteijn-output",
            output,
            &bind,
            w.div_ceil(16),
            h.div_ceil(16),
        );
        self.encode_mipgen(&mut encoder, &texture, w, h);
        queue.submit(Some(encoder.finish()));
        Ok(texture)
    }
}
