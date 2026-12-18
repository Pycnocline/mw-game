//! Shared vertex and index buffers for chunk meshes. Chunk parts are
//! suballocated from a few large pages instead of owning two buffers each, so a
//! pass binds a page once and every chunk draws with `base_vertex` and a first
//! index. Pages are fixed-size; a part larger than a page gets a page of its own.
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
    vertex_count: u32,
}

struct Page {
    vertices: Buffer,
    indices: Buffer,
    vertex_ranges: RangeAlloc,
    index_ranges: RangeAlloc,
}

#[derive(Default)]
pub struct Arena {
    pages: Vec<Page>,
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
        vertex_ranges: RangeAlloc::new(vertices),
        index_ranges: RangeAlloc::new(indices),
    }
}

impl Arena {
    /// Copies a part into a page with room, creating one if none has.
    pub fn alloc(
        &mut self,
        device: &Device,
        queue: &Queue,
        vertex_bytes: &[u8],
        indices: &[u32],
    ) -> Slice {
        let vertex_count = (vertex_bytes.len() / VERTEX_BYTES) as u32;
        let index_count = indices.len() as u32;
        let found = self.pages.iter_mut().enumerate().find_map(|(i, p)| {
            let v = p.vertex_ranges.alloc(vertex_count)?;
            match p.index_ranges.alloc(index_count) {
                Some(x) => Some((i, v, x)),
                None => {
                    p.vertex_ranges.free(v, vertex_count);
                    None
                }
            }
        });
        let (page, base_vertex, first_index) = found.unwrap_or_else(|| {
            let (v, i) = (
                vertex_count.max(PAGE_VERTICES),
                index_count.max(PAGE_INDICES),
            );
            let mut page = new_page(device, v, i);
            let at = (
                page.vertex_ranges.alloc(vertex_count).expect("fresh page"),
                page.index_ranges.alloc(index_count).expect("fresh page"),
            );
            self.pages.push(page);
            (self.pages.len() - 1, at.0, at.1)
        });
        let p = &self.pages[page];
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
            page: page as u32,
            base_vertex,
            first_index,
            index_count,
            vertex_count,
        }
    }

    pub fn free(&mut self, s: &Slice) {
        let p = &mut self.pages[s.page as usize];
        p.vertex_ranges.free(s.base_vertex, s.vertex_count);
        p.index_ranges.free(s.first_index, s.index_count);
    }

    /// Binds a page's buffers for drawing.
    pub fn bind(&self, pass: &mut RenderPass<'_>, page: u32) {
        let p = &self.pages[page as usize];
        pass.set_vertex_buffer(0, p.vertices.slice(..));
        pass.set_index_buffer(p.indices.slice(..), IndexFormat::Uint32);
    }

    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    /// Vertices and indices in use, for diagnostics.
    pub fn used(&self) -> (u32, u32) {
        self.pages.iter().fold((0, 0), |a, p| {
            (a.0 + p.vertex_ranges.used(), a.1 + p.index_ranges.used())
        })
    }
}
