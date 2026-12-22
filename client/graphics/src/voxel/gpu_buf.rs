//! 按需倍增的 GPU 缓冲封装，用于可增长的 `origins` 与间接绘制命令缓冲。
use wgpu::*;

/// 计算下一次扩容后的字节容量（至少满足 `needed` 且不低于原容量的两倍）。
pub fn next_capacity(current: u64, needed: u64) -> u64 {
    if needed <= current {
        return current;
    }
    let mut cap = current.max(256);
    while cap < needed {
        cap = cap.saturating_mul(2);
    }
    cap
}

/// 根据设备上限计算缓冲扩容目标；若 `needed` 超过 `limit` 则钳制到 `limit` 并标记超限。
pub(super) fn clamped_next_capacity(current: u64, needed: u64, limit: u64) -> (u64, bool) {
    let overflow = needed > limit;
    let target = next_capacity(current, needed).min(limit);
    (target, overflow)
}

/// 计算单次 `write_buffer` 安全可写入的字节数（钳制到容量并按 4 字节对齐）。
pub(super) fn clamped_write_len(data_len: usize, capacity: u64) -> usize {
    ((data_len as u64).min(capacity) & !3) as usize
}

/// 可增长的 GPU 缓冲；扩容时由调用方决定是否重建依赖它的 `BindGroup`。
pub(super) struct GrowBuffer {
    buffer: Buffer,
    capacity: u64,
    label: &'static str,
    usage: BufferUsages,
}

impl GrowBuffer {
    pub fn new(device: &Device, label: &'static str, capacity: u64, usage: BufferUsages) -> Self {
        let capacity = capacity.max(16);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size: capacity,
            usage,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            capacity,
            label,
            usage,
        }
    }

    /// 包装已有缓冲（例如管线构建阶段创建的初始 `origins` 缓冲）。
    pub fn from_existing(
        buffer: Buffer,
        capacity: u64,
        label: &'static str,
        usage: BufferUsages,
    ) -> Self {
        Self {
            buffer,
            capacity,
            label,
            usage,
        }
    }

    /// 返回当前缓冲在设备上允许的最大字节数（存储缓冲同时受 `max_storage_buffer_binding_size` 约束）。
    fn max_bytes(&self, device: &Device) -> u64 {
        let limits = device.limits();
        if self.usage.contains(BufferUsages::STORAGE) {
            limits
                .max_buffer_size
                .min(limits.max_storage_buffer_binding_size)
        } else {
            limits.max_buffer_size
        }
    }

    /// 确保缓冲容量至少为 `needed` 字节；若发生重建则返回 `true`。
    /// 超过设备上限时钳制到上限并打印告警，避免超限创建缓冲触发崩溃。
    pub fn ensure(&mut self, device: &Device, needed: u64) -> bool {
        if needed <= self.capacity {
            return false;
        }
        let limit = self.max_bytes(device);
        let (capacity, overflow) = clamped_next_capacity(self.capacity, needed, limit);
        if overflow {
            eprintln!(
                "缓冲 {} 需要 {needed} 字节，超过设备上限 {limit} 字节，已钳制到上限",
                self.label
            );
        }
        if capacity <= self.capacity {
            return false;
        }
        self.buffer = device.create_buffer(&BufferDescriptor {
            label: Some(self.label),
            size: capacity,
            usage: self.usage,
            mapped_at_creation: false,
        });
        self.capacity = capacity;
        true
    }

    /// 写入字节切片，必要时先扩容；返回是否发生了缓冲重建。
    pub fn write_bytes(&mut self, device: &Device, queue: &Queue, data: &[u8]) -> bool {
        if data.is_empty() {
            return false;
        }
        let grown = self.ensure(device, data.len() as u64);
        let len = clamped_write_len(data.len(), self.capacity);
        if len > 0 {
            queue.write_buffer(&self.buffer, 0, &data[..len]);
        }
        grown
    }

    /// 只重写 `all` 里 `range` 这段字节（两端须按 4 字节对齐）；发生扩容时整份重写并返回 `true`。
    pub fn write_range(
        &mut self,
        device: &Device,
        queue: &Queue,
        all: &[u8],
        range: std::ops::Range<usize>,
    ) -> bool {
        if self.ensure(device, all.len() as u64) {
            let len = clamped_write_len(all.len(), self.capacity);
            queue.write_buffer(&self.buffer, 0, &all[..len]);
            return true;
        }
        let end = clamped_write_len(range.end, self.capacity);
        if range.start < end {
            queue.write_buffer(&self.buffer, range.start as u64, &all[range.start..end]);
        }
        false
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    #[allow(dead_code)]
    pub fn capacity(&self) -> u64 {
        self.capacity
    }
}

/// 第 2 组：区块原点，和这些区块所在格子的摆放。
pub(super) fn origin_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    origins: &Buffer,
    place: &Buffer,
) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: origins.as_entire_binding(),
            },
            BindGroupEntry {
                binding: super::spaces::PLACE_BINDING,
                resource: place.as_entire_binding(),
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_grows_by_powers_of_two() {
        assert_eq!(next_capacity(1024, 512), 1024);
        assert_eq!(next_capacity(1024, 1024), 1024);
        assert_eq!(next_capacity(1024, 1025), 2048);
        assert_eq!(next_capacity(1024, 5000), 8192);
        assert_eq!(next_capacity(0, 100), 256);
    }

    #[test]
    fn capacity_clamps_to_storage_limit() {
        assert_eq!(clamped_next_capacity(1024, 1500, 4096), (2048, false));
        assert_eq!(clamped_next_capacity(1024, 3000, 3500), (3500, false));
        assert_eq!(clamped_next_capacity(1024, 5000, 4096), (4096, true));
        assert_eq!(clamped_write_len(5000, 4096), 4096);
        assert_eq!(clamped_write_len(5000, 4095), 4092);
    }
}
