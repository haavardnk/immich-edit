mod budget;
pub(crate) mod buffer;
pub mod context;
mod dispatch;
pub mod display_depth;
mod helpers;
mod limits;
pub mod memory;
pub mod passes;
pub mod readback;
mod renderer;
mod resources;
pub mod shader_builder;
#[cfg(test)]
mod shader_validation;
pub mod source;
pub(crate) mod texture;
mod texture_pool;
mod timer;
#[cfg(test)]
mod uniform_layout;
mod uniform_pool;
mod uniforms;

#[cfg(feature = "web")]
pub use renderer::DisplayMeta;
pub use renderer::GpuPoolStats;
#[cfg(feature = "native")]
pub use renderer::WorkingBytes;
pub use renderer::{DisplayFrame, GpuRenderer, GpuRendererOptions, RenderPlan};
pub use source::LinearSource;
#[cfg(feature = "native")]
pub use source::RenderSource;
