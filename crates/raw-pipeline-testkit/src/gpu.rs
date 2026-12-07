use raw_pipeline::GpuRenderer;
use raw_pipeline::GpuRendererOptions;

pub fn renderer() -> GpuRenderer {
    renderer_with(GpuRendererOptions::default())
}

pub fn renderer_with(options: GpuRendererOptions) -> GpuRenderer {
    GpuRenderer::with_options(options).unwrap_or_else(|e| panic!("gpu renderer: {e}"))
}
