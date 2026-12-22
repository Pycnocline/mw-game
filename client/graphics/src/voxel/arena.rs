//! Shared vertex buffers for chunk meshes. Chunk parts are suballocated from a
//! few large pages instead of owning a buffer each, so a pass binds a page once
//! and every chunk draws with `base_vertex`. Indices are one small buffer that
//! all pages share, see `quads`. Pages are fixed-size; a part larger than a page gets a page of its own.
//! Empty pages are released on `free` while keeping one spare empty page to
//! avoid thrashing buffer allocations at streaming boundaries.
use super::range_alloc::RangeAlloc;
use crate::memory::PageUse;
use mw_scene::voxel::vertex::VERTEX_BYTES;
use wgpu::*;

#[cfg(test)]
mod tests;

/// Vertices in a standard page.
pub const PAGE_VERTICES: u32 = 1 << 20;

/// Where one chunk part lives.
#[derive(Clone, Copy, Debug)]
pub struct Slice {
    pub page: u32,
    /// Offset of the part's first vertex, passed as `base_vertex`.
    pub base_vertex: u32,
    pub vertex_count: u32,
}

struct PageSlot<T> {
    payload: T,
    vertex_ranges: RangeAlloc,
}

impl<T> PageSlot<T> {
    fn is_empty(&self) -> bool {
        self.vertex_ranges.used() == 0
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
    fn alloc_with(&mut self, vertex_count: u32, make: impl FnOnce(u32) -> T) -> (u32, u32) {
        let found = self.slots.iter_mut().enumerate().find_map(|(i, slot)| {
            let p = slot.as_mut()?;
            Some((i, p.vertex_ranges.alloc(vertex_count)?))
        });
        if let Some((page, base_vertex)) = found {
            return (page as u32, base_vertex);
        }
        let size = vertex_count.max(PAGE_VERTICES);
        let mut slot = PageSlot {
            payload: make(size),
            vertex_ranges: RangeAlloc::new(size),
        };
        let base_vertex = slot.vertex_ranges.alloc(vertex_count).expect("fresh page");
        let page = if let Some(hole) = self.slots.iter().position(Option::is_none) {
            self.slots[hole] = Some(slot);
            hole
        } else {
            self.slots.push(Some(slot));
            self.slots.len() - 1
        };
        (page as u32, base_vertex)
    }

    /// 归还区间；若整页已空闲且已存在其他备用空页，则释放底层缓冲并返回 `true`。
    /// 始终最多保留 1 张备用空页，避免流式边界反复创建/销毁大缓冲。
    fn free(&mut self, s: &Slice) -> bool {
        let Some(p) = self.slots.get_mut(s.page as usize).and_then(Option::as_mut) else {
            return false;
        };
        p.vertex_ranges.free(s.base_vertex, s.vertex_count);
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

    fn used(&self) -> u32 {
        let live = self.slots.iter().flatten();
        live.map(|p| p.vertex_ranges.used()).sum()
    }
}

pub struct Arena {
    pool: PagePool<Buffer>,
    /// 顶点页的资源名，显存明细按它归类。
    label: &'static str,
    /// 全部页共用的索引。
    indices: Buffer,
}

impl Arena {
    /// `label` 是顶点页的资源名；`indices` 由 `quads::index_buffer` 建一份，各处共用。
    pub fn new(label: &'static str, indices: Buffer) -> Self {
        Self {
            pool: PagePool::default(),
            label,
            indices,
        }
    }

    /// Copies a part into a page with room, reusing empty slots or creating one.
    pub fn alloc(&mut self, device: &Device, queue: &Queue, vertex_bytes: &[u8]) -> Slice {
        let vertex_count = (vertex_bytes.len() / VERTEX_BYTES) as u32;
        let (page, base_vertex) = self.pool.alloc_with(vertex_count, |size| {
            device.create_buffer(&BufferDescriptor {
                label: Some(self.label),
                size: u64::from(size) * VERTEX_BYTES as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        queue.write_buffer(
            self.pool.get(page),
            u64::from(base_vertex) * VERTEX_BYTES as u64,
            vertex_bytes,
        );
        Slice {
            page,
            base_vertex,
            vertex_count,
        }
    }

    /// 释放一个切片；所在页空闲且已有备用空页时立即释放 GPU 缓冲。
    pub fn free(&mut self, s: &Slice) {
        self.pool.free(s);
    }

    /// Binds a page and the shared indices for drawing.
    pub fn bind(&self, pass: &mut RenderPass<'_>, page: u32) {
        pass.set_vertex_buffer(0, self.pool.get(page).slice(..));
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint16);
    }

    /// 当前存活的缓冲页数（已释放的空页不计入）。
    pub fn pages(&self) -> usize {
        self.pool.live_pages()
    }

    /// Vertices in use, for diagnostics.
    pub fn used(&self) -> u32 {
        self.pool.used()
    }

    /// 页占的显存，和其中真正放了网格的部分。
    pub fn usage(&self) -> PageUse {
        let bytes = |vertices: u32| u64::from(vertices) * VERTEX_BYTES as u64;
        let live = self.pool.slots.iter().flatten();
        PageUse {
            pages: self.pages(),
            reserved: live.map(|p| bytes(p.vertex_ranges.size())).sum(),
            used: bytes(self.pool.used()),
        }
    }
}
