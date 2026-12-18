//! Chunk storage inside the renderer: upload by revision, removal, counts.
use super::arena::{Arena, Slice};
use super::{GpuChunk, VoxelRenderer, PLACEHOLDER};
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
            // Dynamic models on this chunk survive a terrain rebuild.
            let extra = self.chunks.get_mut(&m.key).and_then(|c| c.extra.take());
            self.remove(m.key);
            let chunk = GpuChunk {
                revision: m.revision,
                opaque: upload_part(&mut self.arena, device, &self.queue, &m.opaque),
                translucent: upload_part(&mut self.arena, device, &self.queue, &m.translucent),
                extra,
            };
            self.chunks.insert(m.key, chunk);
        }
    }

    pub fn remove(&mut self, key: [i32; 3]) {
        if let Some(c) = self.chunks.remove(&key) {
            for s in [c.opaque, c.translucent, c.extra].iter().flatten() {
                self.arena.free(s);
            }
        }
    }

    /// Replaces all dynamic models (dropped items): the previous set is freed
    /// and `meshes` (their opaque parts) take its place. Call once per frame
    /// with the current set; an empty slice removes them all.
    pub fn set_dynamic(&mut self, device: &Device, meshes: &[ChunkMesh]) {
        for key in std::mem::take(&mut self.dynamic_keys) {
            let Some(chunk) = self.chunks.get_mut(&key) else {
                continue;
            };
            if let Some(s) = chunk.extra.take() {
                self.arena.free(&s);
            }
            let bare = chunk.opaque.is_none() && chunk.translucent.is_none();
            if bare && chunk.revision == PLACEHOLDER {
                self.chunks.remove(&key);
            }
        }
        for m in meshes {
            let Some(slice) = upload_part(&mut self.arena, device, &self.queue, &m.opaque) else {
                continue;
            };
            let chunk = self.chunks.entry(m.key).or_insert_with(|| GpuChunk {
                revision: PLACEHOLDER,
                ..GpuChunk::default()
            });
            chunk.extra = Some(slice);
            self.dynamic_keys.push(m.key);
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
