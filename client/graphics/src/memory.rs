//! 显存占用：总量，以及按资源名字合计的明细。名字就是创建贴图和缓冲时写的 `label`。

use std::collections::HashMap;
use wgpu::Device;

mod groups;

/// 图形设备占用的显存（含显卡可见的内存）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpuMemory {
    /// 贴图和缓冲实际用掉的字节数。
    pub used: u64,
    /// 向驱动要来的字节数，含大块里还空着的部分。
    pub reserved: u64,
    /// 从大到小。
    pub items: Vec<MemoryUse>,
    /// 按用途合计，顺序固定，没用到的用途也在。
    pub groups: Vec<MemoryUse>,
}

/// 同名资源的合计。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryUse {
    pub name: String,
    pub count: usize,
    pub bytes: u64,
}

/// 一组网格页：向显卡要了多少，真正放了东西的有多少。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageUse {
    pub pages: usize,
    pub reserved: u64,
    pub used: u64,
}

impl GpuMemory {
    pub(crate) fn of(device: &Device) -> Option<Self> {
        let r = device.generate_allocator_report()?;
        let items = group(r.allocations.iter().map(|a| (a.name.as_str(), a.size)));
        Some(Self {
            used: r.total_allocated_bytes,
            reserved: r.total_reserved_bytes,
            groups: by_purpose(&items),
            items,
        })
    }

    /// 还没登记用途的资源名，从大到小。
    pub fn unsorted(&self) -> impl Iterator<Item = &MemoryUse> {
        let other = |i: &&MemoryUse| groups::group_of(&i.name) == groups::OTHER;
        self.items.iter().filter(other)
    }
}

/// 在别的线程里清点显存用。拿着它会让图形设备多活一会儿，用完就放掉。
pub struct MemoryProbe(Device);

impl MemoryProbe {
    pub(crate) fn new(device: &Device) -> Self {
        Self(device.clone())
    }

    /// 同 [`Renderer::gpu_memory`](crate::Renderer::gpu_memory)。
    pub fn read(&self) -> Option<GpuMemory> {
        GpuMemory::of(&self.0)
    }
}

fn by_purpose(items: &[MemoryUse]) -> Vec<MemoryUse> {
    let sum = |name: &str| {
        let own = items.iter().filter(|i| groups::group_of(&i.name) == name);
        own.fold((0, 0), |a, i| (a.0 + i.count, a.1 + i.bytes))
    };
    let named = groups::GROUPS.iter().map(|name| {
        let (count, bytes) = sum(name);
        MemoryUse {
            name: (*name).to_owned(),
            count,
            bytes,
        }
    });
    named.collect()
}

fn group<'a>(each: impl Iterator<Item = (&'a str, u64)>) -> Vec<MemoryUse> {
    let mut sums: HashMap<&str, (usize, u64)> = HashMap::new();
    for (name, bytes) in each {
        let s = sums.entry(name).or_default();
        s.0 += 1;
        s.1 += bytes;
    }
    let mut items: Vec<_> = sums
        .into_iter()
        .map(|(name, (count, bytes))| MemoryUse {
            name: name.to_owned(),
            count,
            bytes,
        })
        .collect();
    items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_names_add_up_and_the_largest_comes_first() {
        let items = group([("a", 10), ("b", 25), ("a", 20)].into_iter());
        let got: Vec<_> = items
            .iter()
            .map(|i| (i.name.as_str(), i.count, i.bytes))
            .collect();
        assert_eq!(got, [("a", 2, 30), ("b", 1, 25)]);
    }

    #[test]
    fn every_byte_lands_in_exactly_one_purpose() {
        let each = [("scene depth", 7), ("tiles", 5), ("no such label", 3)];
        let items = group(each.into_iter());
        let groups = by_purpose(&items);
        assert_eq!(groups.iter().map(|g| g.bytes).sum::<u64>(), 15);
        let of = |name: &str| groups.iter().find(|g| g.name == name).map(|g| g.bytes);
        assert_eq!(of("depth"), Some(7));
        assert_eq!(of("other"), Some(3));
    }
}
