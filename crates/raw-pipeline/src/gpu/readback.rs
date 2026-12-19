// color-space: sRGB-encoded Rgba8Unorm in (after tone-map in process or effects_tone) → 8-bit sRGB bytes out
#[cfg(feature = "native")]
use std::sync::mpsc::TryRecvError;
#[cfg(feature = "native")]
use std::time::Duration;

use wgpu::{
    Buffer, BufferDescriptor, BufferUsages, CommandEncoder, Device, MapMode, Origin3d,
    TexelCopyBufferInfo, TexelCopyBufferLayout, Texture, TextureAspect,
};

#[cfg(feature = "native")]
use super::context::GpuContext;
use super::texture::extent_2d;
#[cfg(feature = "native")]
use crate::cancel::CancelToken;
use crate::{PipelineError, PipelineResult};

#[cfg(feature = "native")]
const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(1);

const ROW_ALIGN: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

pub(crate) fn padded_row(width: u32, bpp: u32) -> u32 {
    let unpadded = width * bpp;
    let rem = unpadded % ROW_ALIGN;
    if rem == 0 {
        unpadded
    } else {
        unpadded + (ROW_ALIGN - rem)
    }
}

pub(crate) fn readback_size(width: u32, height: u32, bpp: u32) -> u64 {
    padded_row(width, bpp) as u64 * height as u64
}

pub fn make_readback_buffer(device: &Device, width: u32, height: u32) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("readback"),
        size: readback_size(width, height, 4),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}

pub fn make_readback_buffer_wide(
    device: &Device,
    label: &'static str,
    width: u32,
    height: u32,
) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: readback_size(width, height, 8),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}

pub fn copy_texture_to_buffer(
    encoder: &mut CommandEncoder,
    texture: &Texture,
    buffer: &Buffer,
    width: u32,
    height: u32,
) {
    let bpp: u32 = match texture.format() {
        wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rgba16Uint => 8,
        _ => 4,
    };
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        TexelCopyBufferInfo {
            buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row(width, bpp)),
                rows_per_image: Some(height),
            },
        },
        extent_2d((width, height)),
    );
}

#[cfg(feature = "native")]
pub fn map_buffer_cancellable(
    ctx: &GpuContext,
    buffer: &Buffer,
    cancel: Option<&CancelToken>,
) -> PipelineResult<()> {
    let slice = buffer.slice(..);
    let (sender, receiver) = std::sync::mpsc::channel();
    slice.map_async(MapMode::Read, move |r| {
        let _ = sender.send(r);
    });
    let mut cancelled = false;
    loop {
        let _ = ctx.device.poll(wgpu::PollType::Poll);
        match receiver.try_recv() {
            Ok(result) => {
                let map_err = result.err();
                if cancelled {
                    if map_err.is_none() {
                        buffer.unmap();
                    }
                    return Err(crate::PipelineError::Cancelled);
                }
                if let Some(e) = map_err {
                    return Err(PipelineError::Render(format!("readback map: {e}")));
                }
                return Ok(());
            }
            Err(TryRecvError::Empty) => {
                if !cancelled
                    && let Some(tok) = cancel
                    && tok.is_cancelled()
                {
                    cancelled = true;
                }
                std::thread::sleep(CANCEL_POLL_INTERVAL);
            }
            Err(TryRecvError::Disconnected) => {
                return Err(PipelineError::Render("readback channel closed".into()));
            }
        }
    }
}

#[cfg(feature = "web")]
pub async fn map_read(buffer: &Buffer) -> PipelineResult<()> {
    let (sender, receiver) = futures_channel::oneshot::channel();
    buffer.slice(..).map_async(MapMode::Read, move |r| {
        let _ = sender.send(r);
    });
    match receiver.await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(PipelineError::Render(format!("readback map: {e}"))),
        Err(_) => Err(PipelineError::Render("readback channel closed".into())),
    }
}

pub fn mapped_range(slice: &wgpu::BufferSlice) -> PipelineResult<wgpu::BufferView> {
    slice
        .get_mapped_range()
        .map_err(|e| PipelineError::Render(format!("readback range: {e}")))
}

#[cfg(feature = "native")]
pub fn read_rgba8(
    ctx: &GpuContext,
    buffer: &Buffer,
    width: u32,
    height: u32,
    cancel: Option<&CancelToken>,
) -> PipelineResult<Vec<u8>> {
    let padded = padded_row(width, 4) as usize;
    let unpadded = (width * 4) as usize;
    map_buffer_cancellable(ctx, buffer, cancel)?;
    let slice = buffer.slice(..);

    let data = mapped_range(&slice)?;
    let mut out = Vec::with_capacity(unpadded * height as usize);
    for row in 0..height as usize {
        let start = row * padded;
        out.extend_from_slice(&data[start..start + unpadded]);
    }
    drop(data);
    buffer.unmap();
    Ok(out)
}

#[cfg(feature = "native")]
pub fn read_r32float_as_f16(
    ctx: &GpuContext,
    buffer: &Buffer,
    width: u32,
    height: u32,
    cancel: Option<&CancelToken>,
) -> PipelineResult<Vec<half::f16>> {
    map_buffer_cancellable(ctx, buffer, cancel)?;
    r32float_as_f16(buffer, width, height)
}

#[cfg(feature = "web")]
pub async fn read_r32float_as_f16_async(
    buffer: &Buffer,
    width: u32,
    height: u32,
) -> PipelineResult<Vec<half::f16>> {
    map_read(buffer).await?;
    r32float_as_f16(buffer, width, height)
}

fn r32float_as_f16(buffer: &Buffer, width: u32, height: u32) -> PipelineResult<Vec<half::f16>> {
    let padded = padded_row(width, 4) as usize;
    let unpadded = (width * 4) as usize;
    let slice = buffer.slice(..);
    let data = mapped_range(&slice)?;
    let mut out = Vec::with_capacity(width as usize * height as usize);
    for row in 0..height as usize {
        let start = row * padded;
        out.extend(
            data[start..start + unpadded]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| half::f16::from_f32(f32::from_le_bytes(*b))),
        );
    }
    drop(data);
    buffer.unmap();
    Ok(out)
}

#[cfg(feature = "web")]
pub async fn read_rgba8_async(buffer: &Buffer, width: u32, height: u32) -> PipelineResult<Vec<u8>> {
    let padded = padded_row(width, 4) as usize;
    let unpadded = (width * 4) as usize;
    map_read(buffer).await?;
    let slice = buffer.slice(..);
    let data = mapped_range(&slice)?;
    let mut out = Vec::with_capacity(unpadded * height as usize);
    for row in 0..height as usize {
        let start = row * padded;
        out.extend_from_slice(&data[start..start + unpadded]);
    }
    drop(data);
    buffer.unmap();
    Ok(out)
}

#[cfg(feature = "native")]
pub fn read_rgba16uint_as_rgb(
    ctx: &GpuContext,
    buffer: &Buffer,
    width: u32,
    height: u32,
    cancel: Option<&CancelToken>,
) -> PipelineResult<Vec<u16>> {
    let padded = padded_row(width, 8) as usize;
    let unpadded_bytes = (width * 8) as usize;
    map_buffer_cancellable(ctx, buffer, cancel)?;
    let slice = buffer.slice(..);

    let data = mapped_range(&slice)?;
    let mut out = Vec::with_capacity((width * height) as usize * 3);
    for row in 0..height as usize {
        let start = row * padded;
        let row_u16: &[u16] = bytemuck::cast_slice(&data[start..start + unpadded_bytes]);
        for px in row_u16.as_chunks::<4>().0 {
            out.extend_from_slice(&px[..3]);
        }
    }
    drop(data);
    buffer.unmap();
    Ok(out)
}

#[cfg(feature = "native")]
pub fn read_u32_ranges(
    ctx: &GpuContext,
    buffer: &Buffer,
    ranges: &[std::ops::Range<u64>],
    cancel: Option<&CancelToken>,
) -> PipelineResult<Vec<Vec<u32>>> {
    map_buffer_cancellable(ctx, buffer, cancel)?;
    take_u32_ranges(buffer, ranges)
}

#[cfg(feature = "web")]
pub async fn read_u32_ranges_async(
    buffer: &Buffer,
    ranges: &[std::ops::Range<u64>],
) -> PipelineResult<Vec<Vec<u32>>> {
    map_read(buffer).await?;
    take_u32_ranges(buffer, ranges)
}

fn take_u32_ranges(
    buffer: &Buffer,
    ranges: &[std::ops::Range<u64>],
) -> PipelineResult<Vec<Vec<u32>>> {
    let slice = buffer.slice(..);
    let data = mapped_range(&slice)?;
    let out = ranges
        .iter()
        .map(|r| bytemuck::pod_collect_to_vec(&data[r.start as usize..r.end as usize]))
        .collect();
    drop(data);
    buffer.unmap();
    Ok(out)
}
