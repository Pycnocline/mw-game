//! Shared vertex and index buffers for chunk meshes. Chunk parts are
//! suballocated from a few large pages instead of owning two buffers each, so a
//! pass binds a page once and every chunk draws with `base_vertex` and a first
//! index. Pages are fixed-size; a part larger than a page gets a page of its own.
//! Empty pages are released on `free` while keeping one spare empty page to
//! avoid thrashing buffer allocations at streaming boundaries.
use super::range_alloc::RangeAlloc;
use crate::memory::PageUse;
use mw_scene::voxel::vertex::VERTEX_BYTES;
use wgpu::*;

#[cfg(test)]
mod tests;

/// Vertices and indices in a standard page.
pub const PAGE_VERTICES: u32 = 1 << 20;
pub const PAGE_INDICES: u32 = 3 << 19;

/// Where one chunk part lives.
#[derive(Clone, Copy, Debug)]
pub struct Slice {
    pub page: u32,
    /// Offset of the part's first vertex, passed as `base_vertex`.
    pub base_vertex: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub vertex_count: u32,
}

struct Page {
    vertices: Buffer,
    indices: Buffer,
}

struct PageSlot<T> {
    payload: T,
    vertex_ranges: RangeAlloc,
    index_ranges: RangeAlloc,
}

impl<T> PageSlot<T> {
    fn is_empty(&self) -> bool {
        self.vertex_ranges.used() == 0 && self.index_ranges.used() == 0
    }
}

/// 支持空页回收（保留 1 张备用空页）与空槽复用的通用页池，纯记账逻辑便于无头单测验证。
struct PagePool<T> {
    slots: Vec<Option<PageSlot<T>>>,
}

impl<T> Default for PagePool<T> {
    fn default() -> Self {
        Self { slots: Vec::new() }
    }
}

impl<T> PagePool<T> {
    fn alloc_with(
        &mut self,
        vertex_count: u32,
        index_count: u32,
        make: impl FnOnce(u32, u32) -> T,
    ) -> (u32, u32, u32) {
        let found = self.slots.iter_mut().enumerate().find_map(|(i, slot)| {
            let p = slot.as_mut()?;
            let v = p.vertex_ranges.alloc(vertex_count)?;
            match p.index_ranges.alloc(index_count) {
                Some(x) => Some((i, v, x)),
                None => {
                    p.vertex_ranges.free(v, vertex_count);
                    None
                }
            }
        });
        if let Some((page, base_vertex, first_index)) = found {
            return (page as u32, base_vertex, first_index);
        }
        let (v, i) = (
            vertex_count.max(PAGE_VERTICES),
            index_count.max(PAGE_INDICES),
        );
        let mut slot = PageSlot {
            payload: make(v, i),
            vertex_ranges: RangeAlloc::new(v),
            index_ranges: RangeAlloc::new(i),
        };
        let base_vertex = slot.vertex_ranges.alloc(vertex_count).expect("fresh page");
        let first_index = slot.index_ranges.alloc(index_count).expect("fresh page");
        let page = if let Some(hole) = self.slots.iter().position(Option::is_none) {
            self.slots[hole] = Some(slot);
            hole
        } else {
            self.slots.push(Some(slot));
            self.slots.len() - 1
        };
        (page as u32, base_vertex, first_index)
    }

    /// 归还区间；若整页已空闲且已存在其他备用空页，则释放底层缓冲并返回 `true`。
    /// 始终最多保留 1 张备用空页，避免流式边界反复创建/销毁大缓冲。
    fn free(&mut self, s: &Slice) -> bool {
        let Some(p) = self.slots.get_mut(s.page as usize).and_then(Option::as_mut) else {
            return false;
        };
        p.vertex_ranges.free(s.base_vertex, s.vertex_count);
        p.index_ranges.free(s.first_index, s.index_count);
        if p.is_empty() && self.empty_pages() > 1 {
            self.slots[s.page as usize] = None;
            while matches!(self.slots.last(), Some(None)) {
                self.slots.pop();
            }
            return true;
        }
        false
    }

    fn empty_pages(&self) -> usize {
        self.slots.iter().flatten().filter(|p| p.is_empty()).count()
    }

    fn get(&self, page: u32) -> &T {
        &self.slots[page as usize]
            .as_ref()
            .expect("live page")
            .payload
    }

    fn live_pages(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    fn used(&self) -> (u32, u32) {
        self.slots.iter().flatten().fold((0, 0), |a, p| {
            (a.0 + p.vertex_ranges.used(), a.1 + p.index_ranges.used())
        })
    }
}

pub struct Arena {
    pool: PagePool<Page>,
    /// 顶点页和索引页的资源名，显存明细按它归类。
    labels: [&'static str; 2],
}

fn new_page(device: &Device, labels: [&str; 2], vertices: u32, indices: u32) -> Page {
    let make = |label, size: u32, usage| {
        device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size: u64::from(size),
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    };
    Page {
        vertices: make(
            labels[0],
            vertices * VERTEX_BYTES as u32,
            BufferUsages::VERTEX,
        ),
        indices: make(labels[1], indices * 4, BufferUsages::INDEX),
    }
}

impl Arena {
    /// `labels`：顶点页和索引页的资源名。
    pub fn new(labels: [&'static str; 2]) -> Self {
        Self {
            pool: PagePool::default(),
            labels,
        }
    }

    /// Copies a part into a page with room, reusing empty slots or creating one.
    pub fn alloc(
        &mut self,
        device: &Device,
        queue: &Queue,
        vertex_bytes: &[u8],
        indices: &[u32],
    ) -> Slice {
        let vertex_count = (vertex_bytes.len() / VERTEX_BYTES) as u32;
        let index_count = indices.len() as u32;
        let labels = self.labels;
        let make = |v, i| new_page(device, labels, v, i);
        let (page, base_vertex, first_index) =
            self.pool.alloc_with(vertex_count, index_count, make);
        let p = self.pool.get(page);
        queue.write_buffer(
            &p.vertices,
            u64::from(base_vertex) * VERTEX_BYTES as u64,
            vertex_bytes,
        );
        queue.write_buffer(
            &p.indices,
            u64::from(first_index) * 4,
            bytemuck::cast_slice(indices),
        );
        Slice {
            page,
            base_vertex,
            first_index,
            index_count,
            vertex_count,
        }
    }

    /// 释放一个切片；所在页空闲且已有备用空页时立即释放 GPU 缓冲。
    pub fn free(&mut self, s: &Slice) {
        self.pool.free(s);
    }

    /// Binds a page's buffers for drawing.
    pub fn bind(&self, pass: &mut RenderPass<'_>, page: u32) {
        let p = self.pool.get(page);
        pass.set_vertex_buffer(0, p.vertices.slice(..));
        pass.set_index_buffer(p.indices.slice(..), IndexFormat::Uint32);
    }

    /// 当前存活的缓冲页数（已释放的空页不计入）。
    pub fn pages(&self) -> usize {
        self.pool.live_pages()
    }

    /// Vertices and indices in use, for diagnostics.
    pub fn used(&self) -> (u32, u32) {
        self.pool.used()
    }

    /// 页占的显存，和其中真正放了网格的部分。
    pub fn usage(&self) -> PageUse {
        let bytes = |v: u32, i: u32| u64::from(v) * VERTEX_BYTES as u64 + u64::from(i) * 4;
        let (v, i) = self.pool.used();
        let live = self.pool.slots.iter().flatten();
        PageUse {
            pages: self.pages(),
            reserved: live
                .map(|p| bytes(p.vertex_ranges.size(), p.index_ranges.size()))
                .sum(),
            used: bytes(v, i),
        }
    }
}
