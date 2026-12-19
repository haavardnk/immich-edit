use wgpu::{CommandEncoder, Texture, TextureUsages};

use super::GpuRenderer;
use super::dcp::identity_huesat_map;
use super::masks::Retained;
use crate::gpu::dispatch::{bind_group, dispatch_2d, tex};
use crate::gpu::passes::dcp_huesat::huesat_table_view;
use crate::gpu::passes::hdr_gain::{HDR_GAIN_FORMAT, HdrGainParams};
use crate::gpu::texture::full_view;
use crate::gpu::texture_pool::{PooledTexture, TextureKey};
use crate::hdr::HdrGain;

impl GpuRenderer {
    pub(super) fn encode_hdr_gain(
        &self,
        encoder: &mut CommandEncoder,
        gain: &HdrGain<'_>,
        linear: &Texture,
        (w, h): (u32, u32),
        retained: &mut Retained,
    ) -> PooledTexture {
        let _span = tracing::debug_span!("gpu.encode_hdr_gain", w = w, h = h).entered();
        let device = &self.ctx.device;
        let pass = self.passes.hdr_gain(&self.ctx);
        let table = gain.look.unwrap_or_else(|| identity_huesat_map());
        let target = self.texture_pool.acquire(
            device,
            TextureKey::new(
                HDR_GAIN_FORMAT,
                w,
                h,
                1,
                TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC,
            ),
            "hdr-gain",
        );
        let uniform = self.uniform(&HdrGainParams::new(gain, table), "hdr-gain-uniform");
        let src_view = full_view(linear);
        let table_view = huesat_table_view(&self.get_or_upload_huesat_texture(table));
        let gain_view = full_view(&target);
        let bg = bind_group(
            device,
            "hdr-gain-bg",
            &pass.layout,
            &[
                uniform.as_entire_binding(),
                tex(&src_view),
                tex(&table_view),
                tex(&gain_view),
            ],
        );
        dispatch_2d(
            encoder,
            "hdr-gain",
            &pass.pipeline,
            &bg,
            w.div_ceil(16),
            h.div_ceil(16),
        );
        retained.uniforms.push(uniform);
        target
    }
}
