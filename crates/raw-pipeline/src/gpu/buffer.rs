use wgpu::{Buffer, BufferDescriptor, BufferUsages, Device, Queue};

pub(crate) fn upload_buffer(
    device: &Device,
    queue: &Queue,
    label: &str,
    contents: &[u8],
    usage: BufferUsages,
) -> Buffer {
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: contents.len() as u64,
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buffer, 0, contents);
    buffer
}
