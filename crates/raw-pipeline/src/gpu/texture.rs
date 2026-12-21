use wgpu::{
    Device, Extent3d, Queue, TexelCopyBufferLayout, Texture, TextureDescriptor, TextureDimension,
    TextureFormat, TextureUsages, TextureView, TextureViewDescriptor, TextureViewDimension,
};

pub(super) const STORAGE_SAMPLED: TextureUsages =
    TextureUsages::STORAGE_BINDING.union(TextureUsages::TEXTURE_BINDING);
pub(super) const STORAGE_SAMPLED_SRC: TextureUsages =
    STORAGE_SAMPLED.union(TextureUsages::COPY_SRC);

pub(super) fn extent_2d((width, height): (u32, u32)) -> Extent3d {
    Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn descriptor(
    label: Option<&str>,
    format: TextureFormat,
    size: Extent3d,
    dimension: TextureDimension,
    mip_level_count: u32,
    usage: TextureUsages,
) -> TextureDescriptor<'_> {
    TextureDescriptor {
        label,
        size,
        mip_level_count,
        sample_count: 1,
        dimension,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    }
}

pub(super) fn texture_size(format: TextureFormat, dims: (u32, u32), mip_level_count: u32) -> u64 {
    descriptor(
        None,
        format,
        extent_2d(dims),
        TextureDimension::D2,
        mip_level_count,
        TextureUsages::empty(),
    )
    .theoretical_memory_footprint()
}

pub(super) fn texture_2d(
    device: &Device,
    label: &str,
    format: TextureFormat,
    dims: (u32, u32),
    mip_level_count: u32,
    usage: TextureUsages,
) -> Texture {
    device.create_texture(&descriptor(
        Some(label),
        format,
        extent_2d(dims),
        TextureDimension::D2,
        mip_level_count,
        usage,
    ))
}

pub(super) fn texture_array_2d(
    device: &Device,
    label: &str,
    format: TextureFormat,
    (width, height): (u32, u32),
    layers: u32,
    usage: TextureUsages,
) -> Texture {
    let size = Extent3d {
        width,
        height,
        depth_or_array_layers: layers,
    };
    device.create_texture(&descriptor(
        Some(label),
        format,
        size,
        TextureDimension::D2,
        1,
        usage,
    ))
}

pub(super) fn table_texture(
    device: &Device,
    queue: &Queue,
    label: &str,
    dimension: TextureDimension,
    size: Extent3d,
    rgb: &[[f32; 3]],
) -> Texture {
    let rgba: Vec<[f32; 4]> = rgb.iter().map(|&[r, g, b]| [r, g, b, 1.0]).collect();
    let texture = device.create_texture(&descriptor(
        Some(label),
        TextureFormat::Rgba32Float,
        size,
        dimension,
        1,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    ));
    queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(&rgba),
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * 16),
            rows_per_image: Some(size.height),
        },
        size,
    );
    texture
}

pub(super) fn write_texture_2d(
    queue: &Queue,
    texture: &Texture,
    bytes: &[u8],
    bytes_per_row: u32,
    (width, height): (u32, u32),
) {
    queue.write_texture(
        texture.as_image_copy(),
        bytes,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bytes_per_row),
            rows_per_image: Some(height),
        },
        extent_2d((width, height)),
    );
}

pub(super) fn full_view(texture: &Texture) -> TextureView {
    texture.create_view(&TextureViewDescriptor::default())
}

pub(crate) fn volume_view(texture: &Texture) -> TextureView {
    texture.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D3),
        ..Default::default()
    })
}

pub(super) fn mip_view(texture: &Texture, level: u32) -> TextureView {
    texture.create_view(&TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}
