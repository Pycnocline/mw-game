//! Chunk storage inside the renderer: upload by revision, removal, counts.
use super::arena::{Arena, Slice};
use super::{GpuChunk, VoxelRenderer};
use mw_scene::voxel::vertex::pack as pack_vertices;
use mw_scene::voxel::{ChunkMesh, MeshPart};
use wgpu::*;

fn upload_part(
    arena: &mut Arena,
    device: &Device,
    queue: &Queue,
    part: &MeshPart,
) -> Option<Slice> {
    (part.is_valid() && !part.is_empty())
        .then(|| arena.alloc(device, queue, &pack_vertices(&part.vertices), &part.indices))
}

impl VoxelRenderer {
    /// Adds or replaces chunks whose revision changed; unchanged ones are skipped.
    pub fn upload(&mut self, device: &Device, meshes: &[ChunkMesh]) {
        for m in meshes {
            if self
                .chunks
                .get(&m.key)
                .is_some_and(|c| c.revision == m.revision)
            {
                continue;
            }
            self.remove(m.key);
            let chunk = GpuChunk {
                revision: m.revision,
                opaque: upload_part(&mut self.arena, device, &self.queue, &m.opaque),
                translucent: upload_part(&mut self.arena, device, &self.queue, &m.translucent),
            };
            self.chunks.insert(m.key, chunk);
        }
    }

    pub fn remove(&mut self, key: [i32; 3]) {
        if let Some(c) = self.chunks.remove(&key) {
            for s in [c.opaque, c.translucent].iter().flatten() {
                self.arena.free(s);
            }
        }
    }

    pub fn clear(&mut self) {
        let keys: Vec<_> = self.chunks.keys().copied().collect();
        for k in keys {
            self.remove(k);
        }
    }

    pub fn has_chunks(&self) -> bool {
        !self.chunks.is_empty()
    }

    /// Arena pages, and vertices and indices in use, for diagnostics.
    pub fn arena_stats(&self) -> (usize, u32, u32) {
        let (v, i) = self.arena.used();
        (self.arena.pages(), v, i)
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }
}
