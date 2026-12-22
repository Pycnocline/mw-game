//! Shared vertex and index buffers for chunk meshes. Chunk parts are
//! suballocated from a few large pages instead of owning two buffers each, so a
//! pass binds a page once and every chunk draws with `base_vertex` and a first
//! index. Pages are fixed-size; a part larger than a page gets a page of its own.
//! Empty pages are released on `free` while keeping one spare empty page to
//! avoid thrashing buffer allocations at streaming boundaries.
use super::range_alloc::RangeAlloc;
use mw_scene::voxel::vertex::VERTEX_BYTES;
use wgpu::*;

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

#[derive(Default)]
pub struct Arena {
    pool: PagePool<Page>,
}

fn new_page(device: &Device, vertices: u32, indices: u32) -> Page {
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
            "chunk vertex page",
            vertices * VERTEX_BYTES as u32,
            BufferUsages::VERTEX,
        ),
        indices: make("chunk index page", indices * 4, BufferUsages::INDEX),
    }
}

impl Arena {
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
        let (page, base_vertex, first_index) =
            self.pool
                .alloc_with(vertex_count, index_count, |v, i| new_page(device, v, i));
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alloc_slice(pool: &mut PagePool<u32>, next_id: &mut u32, v: u32, i: u32) -> Slice {
        let (page, base_vertex, first_index) = pool.alloc_with(v, i, |_, _| {
            let id = *next_id;
            *next_id += 1;
            id
        });
        Slice {
            page,
            base_vertex,
            first_index,
            index_count: i,
            vertex_count: v,
        }
    }

    #[test]
    fn empty_pages_are_released_back_to_baseline() {
        let mut pool = PagePool::<u32>::default();
        let mut next_id = 0;
        let mut slices = Vec::new();
        // 分配跨多个标准页的大量切片，再交叉增删。
        for _ in 0..80 {
            slices.push(alloc_slice(&mut pool, &mut next_id, 65_536, 98_304));
        }
        assert!(pool.live_pages() >= 5);
        for s in slices.drain(0..40) {
            pool.free(&s);
        }
        assert!(pool.live_pages() < 5, "释放前半页后存活页数应回落");
        for _ in 0..20 {
            slices.push(alloc_slice(&mut pool, &mut next_id, 65_536, 98_304));
        }
        let max_slots = pool.slots.len();
        for s in slices.drain(..) {
            pool.free(&s);
        }
        assert_eq!(pool.live_pages(), 1, "全部释放后应保留 1 张备用空页");
        assert_eq!(pool.empty_pages(), 1);
        assert_eq!(pool.used(), (0, 0));
        assert!(max_slots >= 2);
        let before = next_id;
        let reused = alloc_slice(&mut pool, &mut next_id, 65_536, 98_304);
        assert_eq!(next_id, before, "再次分配应直接复用备用空页，不新建缓冲");
        pool.free(&reused);
        assert_eq!(pool.live_pages(), 1);
    }

    #[test]
    fn freed_middle_page_slot_is_reused_without_growing_vec() {
        let mut pool = PagePool::<u32>::default();
        let mut next_id = 0;
        let p0 = alloc_slice(&mut pool, &mut next_id, PAGE_VERTICES, PAGE_INDICES);
        let p1 = alloc_slice(&mut pool, &mut next_id, PAGE_VERTICES, PAGE_INDICES);
        let p2 = alloc_slice(&mut pool, &mut next_id, PAGE_VERTICES, PAGE_INDICES);
        assert_eq!((p0.page, p1.page, p2.page), (0, 1, 2));
        // 第 1 张空页作为备用空页保留，不销毁重建。
        assert!(!pool.free(&p1));
        assert_eq!(pool.live_pages(), 3);
        let before = next_id;
        let reused = alloc_slice(&mut pool, &mut next_id, PAGE_VERTICES, PAGE_INDICES);
        assert_eq!(reused.page, 1, "应优先复用中间已空闲页槽位");
        assert_eq!(next_id, before, "复用备用空页不应触发新建页");
        assert_eq!(pool.slots.len(), 3);
        // 释放第 1 张空页保留，释放第 2、3 张空页回收。
        assert!(!pool.free(&p0));
        assert!(pool.free(&reused));
        assert!(pool.free(&p2));
        assert_eq!(pool.live_pages(), 1);
        assert_eq!(pool.slots.len(), 1);
    }
}
