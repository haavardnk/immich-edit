use wgpu::{Buffer, BufferDescriptor, BufferUsages};

use super::{map_buffer_cancellable, read_mapped};
use crate::PipelineError;
use crate::cancel::CancelTracker;
use crate::gpu::context::GpuContext;

const BYTES: [u8; 256] = {
    let mut bytes = [0; 256];
    let mut i = 0;
    while i < bytes.len() {
        bytes[i] = i as u8;
        i += 1;
    }
    bytes
};

fn readback(ctx: &GpuContext, mapped_at_creation: bool) -> Buffer {
    ctx.device.create_buffer(&BufferDescriptor {
        label: Some("readback-test"),
        size: BYTES.len() as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation,
    })
}

fn write_and_read(ctx: &GpuContext, buffer: &Buffer) -> Vec<u8> {
    ctx.queue.write_buffer(buffer, 0, &BYTES);
    ctx.queue.submit([]);
    if let Err(e) = map_buffer_cancellable(ctx, buffer, None) {
        panic!("the buffer did not map again: {e}");
    }
    read_mapped(buffer, <[u8]>::to_vec).expect("mapped read")
}

#[test]
fn a_cancelled_readback_returns_cancelled_and_leaves_the_buffer_unmapped() {
    let ctx = GpuContext::new().expect("gpu adapter");
    let buffer = readback(&ctx, false);
    write_and_read(&ctx, &buffer);
    ctx.queue.write_buffer(&buffer, 0, &BYTES);
    ctx.queue.submit([]);
    let tracker = CancelTracker::new();
    let token = tracker.next();
    tracker.cancel_all();
    let result = map_buffer_cancellable(&ctx, &buffer, Some(&token));
    if !matches!(result, Err(PipelineError::Cancelled)) {
        panic!("a cancelled readback returned {result:?}");
    }
    if write_and_read(&ctx, &buffer) != BYTES {
        panic!("the buffer read back the wrong bytes after a cancel");
    }
}

#[test]
fn a_failed_mapped_read_still_unmaps_the_buffer() {
    let ctx = GpuContext::new().expect("gpu adapter");
    let buffer = readback(&ctx, true);
    if read_mapped(&buffer, <[u8]>::len).is_ok() {
        panic!("a write mapping was read as a read mapping");
    }
    if write_and_read(&ctx, &buffer) != BYTES {
        panic!("the buffer read back the wrong bytes after a failed read");
    }
}
