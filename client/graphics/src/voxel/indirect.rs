//! 间接绘制命令的缓冲。
use super::batch::DrawIndexedIndirectArgs;
use super::gpu_buf::GrowBuffer;
use super::INITIAL_DRAWN_CAP;
use wgpu::*;

/// Byte size of one indirect indexed draw command.
const INDIRECT_BYTES: u64 = std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;

// 不支持间接执行的设备也不能创建带 INDIRECT 用途的缓冲。
pub(super) struct IndirectBuffers {
    pub opaque: GrowBuffer,
    pub translucent: GrowBuffer,
}

/// 能放下 `count` 条绘制命令的间接参数缓冲，不够时自己变大。
pub(super) fn indirect_buffer(device: &Device, label: &'static str, count: u64) -> GrowBuffer {
    let usage = BufferUsages::INDIRECT | BufferUsages::COPY_DST;
    GrowBuffer::new(device, label, INDIRECT_BYTES * count, usage)
}

impl IndirectBuffers {
    pub fn new(device: &Device) -> Self {
        Self {
            opaque: indirect_buffer(device, "opaque indirect", INITIAL_DRAWN_CAP as u64),
            translucent: indirect_buffer(device, "translucent indirect", 1024),
        }
    }
}
