use wgpu::{BufferUsages, CommandEncoderDescriptor, Texture};

use super::pyramid::level_dims;
use crate::PipelineResult;
use crate::cancel::CancelToken;
use crate::gpu::readback::{map_buffer_cancellable, padded_row, read_mapped, readback_size, rows};
use crate::gpu::renderer::GpuRenderer;
use crate::gpu::texture::extent_2d;

pub(in crate::gpu::renderer) fn atmosphere_level((w, h): (u32, u32)) -> u32 {
    let max_dim = w.max(h);
    if max_dim <= 256 {
        return 0;
    }
    (max_dim as f32 / 256.0).log2().ceil() as u32
}

impl GpuRenderer {
    pub(in crate::gpu::renderer) fn cached_atmosphere(&self, key: u64) -> Option<[f32; 3]> {
        self.sensor.atmospheres.lock().get(&key).copied()
    }

    pub(in crate::gpu::renderer) fn atmosphere_for(
        &self,
        key: u64,
        estimate: impl FnOnce() -> PipelineResult<[f32; 3]>,
    ) -> PipelineResult<[f32; 3]> {
        if let Some(a) = self.cached_atmosphere(key) {
            tracing::debug!(target: "dehaze", "atm cache hit");
            return Ok(a);
        }
        let atm = estimate()?;
        self.sensor
            .atmosphere_estimates
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.sensor.atmospheres.lock().put(key, atm);
        Ok(atm)
    }

    pub(in crate::gpu::renderer) fn estimate_atmosphere(
        &self,
        src: &Texture,
        (w, h): (u32, u32),
        cancel: Option<&CancelToken>,
    ) -> PipelineResult<[f32; 3]> {
        let _span = tracing::debug_span!("gpu_dehaze_atm", w, h).entered();
        let level = atmosphere_level((w, h)).min(src.mip_level_count().saturating_sub(1));
        self.read_atmosphere(src, level, level_dims((w, h), level), cancel)
    }

    pub(in crate::gpu::renderer) fn read_atmosphere(
        &self,
        src: &Texture,
        level: u32,
        (wl, hl): (u32, u32),
        cancel: Option<&CancelToken>,
    ) -> PipelineResult<[f32; 3]> {
        let buf = self.ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dehaze-atm-readback"),
            size: readback_size(wl, hl, 8),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .ctx
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("dehaze-atm-enc"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: src,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row(wl, 8)),
                    rows_per_image: Some(hl),
                },
            },
            extent_2d((wl, hl)),
        );
        self.ctx.queue.submit(Some(encoder.finish()));

        map_buffer_cancellable(&self.ctx, &buf, cancel)?;
        let rgb = read_mapped(&buf, |data| {
            let mut rgb = Vec::with_capacity((wl * hl) as usize * 3);
            for row in rows(data, wl, hl, 8) {
                let row_u16: &[u16] = bytemuck::cast_slice(row);
                for px in row_u16.as_chunks::<4>().0 {
                    rgb.extend(px[..3].iter().map(|&c| half::f16::from_bits(c).to_f32()));
                }
            }
            rgb
        })?;

        Ok(crate::cpu::dehaze::atmosphere_from_rgb(
            &rgb,
            wl as usize,
            hl as usize,
        ))
    }
}
