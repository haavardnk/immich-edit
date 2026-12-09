use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use rayon::prelude::*;
use wgpu::{
    BufferDescriptor, BufferSize, BufferUsages, CommandEncoderDescriptor, Texture, TextureUsages,
    WriteOnly,
};

use crate::cpu::demosaic::RCD_BORDER;
use crate::frame::RawFrame;
use crate::gpu::dispatch::{bind_group, buf, dispatch_2d, tex};
use crate::gpu::helpers::{
    RcdParams, SuperpixelParams, XtransParams, cfa_to_indices, mip_count, xtrans_to_indices,
};
use crate::gpu::limits::{check_storage_buffer, check_texture};
use crate::gpu::texture::{STORAGE_SAMPLED, mip_view, texture_2d, write_texture_2d};
use crate::sensor_sample::camera_wb_coeffs;
use crate::tile::Rect;
use crate::{PipelineError, PipelineResult};

use super::{GpuRenderer, SensorFrame, SensorShape};

const UPLOAD_CHUNK: usize = 1 << 20;
const SENSOR_USAGE: TextureUsages = STORAGE_SAMPLED.union(TextureUsages::COPY_SRC);

pub(super) fn sensor_dims(frame: &RawFrame, block: usize) -> (u32, u32) {
    (
        (frame.meta.width / block) as u32,
        (frame.meta.height / block) as u32,
    )
}

fn window_data(frame: &RawFrame, window: Rect) -> Cow<'_, [f32]> {
    let stride = frame.meta.width * frame.cpp;
    if window == Rect::full((frame.meta.width as u32, frame.meta.height as u32)) {
        return Cow::Borrowed(&frame.data);
    }
    let span = window.x as usize * frame.cpp..window.right() as usize * frame.cpp;
    Cow::Owned(
        frame
            .data
            .chunks_exact(stride)
            .skip(window.y as usize)
            .take(window.h as usize)
            .flat_map(|row| &row[span.clone()])
            .copied()
            .collect(),
    )
}

fn mosaic_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    data: &[f32],
) -> PipelineResult<wgpu::Buffer> {
    let bytes: &[u8] = bytemuck::cast_slice(data);
    let size = BufferSize::new(bytes.len() as u64)
        .ok_or_else(|| PipelineError::Render(format!("{label}: empty mosaic")))?;
    check_storage_buffer(&device.limits(), "mosaic", size.get())?;
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: size.get(),
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut view = queue
        .write_buffer_with(&buffer, 0, size)
        .ok_or_else(|| PipelineError::Render(format!("{label}: staging write failed")))?;
    let (chunks, mut tail) = view.slice(..).into_chunks::<UPLOAD_CHUNK>();
    let (head, rest) = bytes.split_at(chunks.len() * UPLOAD_CHUNK);
    chunks
        .into_iter()
        .collect::<Vec<_>>()
        .into_par_iter()
        .zip(head.par_chunks_exact(UPLOAD_CHUNK))
        .for_each(|(dst, src)| WriteOnly::<[u8]>::from(dst).copy_from_slice(src));
    tail.copy_from_slice(rest);
    Ok(buffer)
}

impl GpuRenderer {
    pub(super) fn get_or_demosaic(
        &self,
        frame: &RawFrame,
        shape: &SensorShape,
    ) -> PipelineResult<Arc<SensorFrame>> {
        let cache = match shape.block {
            Some(_) => &self.sensor.superpixels,
            None => &self.sensor.frames,
        };
        let key = {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            frame.id.hash(&mut h);
            shape.block.hash(&mut h);
            h.finish()
        };
        if let Some(c) = cache.lock().get(&key).cloned() {
            return Ok(c);
        }
        let cached = self.demosaic(frame, shape, Rect::full(shape.sensor()))?;
        cache.lock().put(key, cached.clone());
        Ok(cached)
    }

    pub(super) fn demosaic(
        &self,
        frame: &RawFrame,
        shape: &SensorShape,
        rect: Rect,
    ) -> PipelineResult<Arc<SensorFrame>> {
        check_texture(&self.ctx.device.limits(), "sensor", rect.dims())?;
        let window = shape.mosaic_window(frame, rect);
        let data = window_data(frame, window);
        let texture = match shape.block {
            Some(block) => self.superpixel_to_texture(frame, block, &data, window, rect)?,
            None if frame.cpp == 3 => self.upload_rgb_texture(&data, rect),
            None => self.demosaic_to_texture(frame, &data, rect)?,
        };
        Ok(Arc::new(SensorFrame {
            texture: Arc::new(texture),
            rect,
            block: shape.block.unwrap_or(1),
        }))
    }

    fn superpixel_to_texture(
        &self,
        frame: &RawFrame,
        block: usize,
        data: &[f32],
        window: Rect,
        rect: Rect,
    ) -> PipelineResult<Texture> {
        let device = &self.ctx.device;
        let queue = &self.ctx.queue;
        let (period, pattern) = match crate::cpu::demosaic::parse_xtrans(&frame.cfa_pattern) {
            Some(pattern) => (6, xtrans_to_indices(&pattern)),
            None => {
                let cfa = cfa_to_indices(&frame.cfa_pattern);
                let mut pattern = [[1u32; 4]; 9];
                pattern[0] = cfa;
                (2, pattern)
            }
        };
        let params = SuperpixelParams {
            size: [window.w, window.h],
            block: block as u32,
            period,
            pattern,
        };
        let (w, h) = rect.dims();
        let uniform_buf = self.uniform(&params, "superpixel-uniform");
        let raw_buf = mosaic_buffer(device, queue, "superpixel-raw-storage", data)?;
        let texture = texture_2d(
            device,
            "linear-superpixel",
            self.ctx.linear_format,
            (w, h),
            mip_count(w, h),
            SENSOR_USAGE,
        );
        let view = mip_view(&texture, 0);
        let bind = bind_group(
            device,
            "superpixel-bg",
            &self.passes.sensor_stage.demosaic.layout,
            &[uniform_buf.as_entire_binding(), buf(&raw_buf), tex(&view)],
        );
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("superpixel-enc"),
        });
        dispatch_2d(
            &mut encoder,
            "superpixel-pass",
            &self.passes.sensor_stage.demosaic.superpixel,
            &bind,
            w.div_ceil(16),
            h.div_ceil(16),
        );
        self.encode_mipgen(&mut encoder, &texture, w, h);
        queue.submit(Some(encoder.finish()));
        Ok(texture)
    }

    fn upload_rgb_texture(&self, data: &[f32], rect: Rect) -> Texture {
        let (w, h) = rect.dims();
        let _span = tracing::debug_span!("gpu.upload_rgb", w, h).entered();
        let device = &self.ctx.device;
        let queue = &self.ctx.queue;

        let one = half::f16::from_f32(1.0).to_bits();
        let mut rgba_f16 = vec![one; data.len() / 3 * 4];
        rgba_f16
            .par_chunks_exact_mut(4)
            .zip(data.par_chunks_exact(3))
            .for_each(|(dst, rgb)| {
                for (d, s) in dst.iter_mut().zip(rgb) {
                    *d = half::f16::from_f32(*s).to_bits();
                }
            });

        let texture = texture_2d(
            device,
            "linear-uploaded",
            self.ctx.linear_format,
            (w, h),
            mip_count(w, h),
            SENSOR_USAGE | TextureUsages::COPY_DST,
        );
        write_texture_2d(
            queue,
            &texture,
            bytemuck::cast_slice(&rgba_f16),
            w * 8,
            (w, h),
        );

        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("upload-mipgen-enc"),
        });
        self.encode_mipgen(&mut encoder, &texture, w, h);
        queue.submit(Some(encoder.finish()));
        texture
    }

    fn demosaic_to_texture(
        &self,
        frame: &RawFrame,
        data: &[f32],
        rect: Rect,
    ) -> PipelineResult<Texture> {
        let (w, h) = rect.dims();
        let _span = tracing::debug_span!("gpu.demosaic", w, h).entered();
        if frame.cpp != 1 {
            return Err(PipelineError::Unsupported(
                "gpu demosaic requires single-plane bayer frame".into(),
            ));
        }
        if let Some(pattern) = crate::cpu::demosaic::parse_xtrans(&frame.cfa_pattern) {
            return self.xtrans_to_texture(
                &pattern,
                camera_wb_coeffs(frame.meta.wb_coeffs),
                data,
                rect,
            );
        }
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
        let border = RCD_BORDER as u32;
        let padded = (w + 2 * border, h + 2 * border);
        let plane_bytes = u64::from(padded.0) * u64::from(padded.1) * 4;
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

    fn xtrans_to_texture(
        &self,
        pattern: &[u8; 36],
        gains: [f32; 3],
        data: &[f32],
        rect: Rect,
    ) -> PipelineResult<Texture> {
        let (w, h) = rect.dims();
        let _span = tracing::debug_span!("gpu.xtrans", w, h).entered();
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
            "xtrans-uniform",
        );

        let raw_buf = mosaic_buffer(device, queue, "xtrans-raw-storage", data)?;
        let green_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("xtrans-green-storage"),
            size: u64::from(w) * u64::from(h) * 4,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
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

        let green_bind = bind_group(
            device,
            "xtrans-green-bg",
            &self.passes.sensor_stage.xtrans.green.layout,
            &[
                uniform_buf.as_entire_binding(),
                buf(&raw_buf),
                buf(&green_buf),
            ],
        );
        let rgb_bind = bind_group(
            device,
            "xtrans-rgb-bg",
            &self.passes.sensor_stage.xtrans.rgb.layout,
            &[
                uniform_buf.as_entire_binding(),
                buf(&raw_buf),
                buf(&green_buf),
                tex(&view),
            ],
        );

        let gx = w.div_ceil(16);
        let gy = h.div_ceil(16);
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("xtrans-enc"),
        });
        dispatch_2d(
            &mut encoder,
            "xtrans-green-pass",
            &self.passes.sensor_stage.xtrans.green.pipeline,
            &green_bind,
            gx,
            gy,
        );
        dispatch_2d(
            &mut encoder,
            "xtrans-rgb-pass",
            &self.passes.sensor_stage.xtrans.rgb.pipeline,
            &rgb_bind,
            gx,
            gy,
        );
        self.encode_mipgen(&mut encoder, &texture, w, h);
        queue.submit(Some(encoder.finish()));
        Ok(texture)
    }
}
