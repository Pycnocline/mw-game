//! Chunk storage inside the renderer: upload by revision, removal, counts.
use super::arena::{Arena, Slice};
use super::stats::VoxelStats;
use super::{GpuChunk, VoxelRenderer, PLACEHOLDER};
use mw_scene::voxel::vertex::pack as pack_vertices;
use mw_scene::voxel::{ChunkMesh, Frustum, MeshPart};
use std::collections::HashSet;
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
                translucent: upload_part(
                    &mut self.translucent_arena,
                    device,
                    &self.queue,
                    &m.translucent,
                ),
                extra,
            };
            self.chunks.insert(m.key, chunk);
        }
    }

    pub fn remove(&mut self, key: [i32; 3]) {
        if let Some(c) = self.chunks.remove(&key) {
            for s in [c.opaque, c.extra].iter().flatten() {
                self.arena.free(s);
            }
            if let Some(s) = &c.translucent {
                self.translucent_arena.free(s);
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
        let (tv, ti) = self.translucent_arena.used();
        (
            self.arena.pages() + self.translucent_arena.pages(),
            v + tv,
            i + ti,
        )
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// 已上传到 GPU 的地形区块数（不含仅挂载动态模型的占位条目）。
    pub fn uploaded_chunk_count(&self) -> usize {
        self.chunks
            .values()
            .filter(|c| c.revision != PLACEHOLDER)
            .count()
    }

    /// 指定区块坐标是否已上传地形网格（不含仅挂载动态模型的占位条目）。
    pub fn has_uploaded_chunk(&self, key: [i32; 3]) -> bool {
        self.chunks
            .get(&key)
            .is_some_and(|c| c.revision != PLACEHOLDER)
    }

    /// 最近一次 `prepare` 选入绘制队列的区块键列表。
    pub fn drawn_keys(&self) -> &[[i32; 3]] {
        &self.opaque_draw
    }

    /// 返回上一帧的体素渲染统计结果（`draw` 尚未执行时读到的是上一帧数据），并刷新当前实时 `Arena` 页数与占用。
    pub fn voxel_stats(&self) -> VoxelStats {
        let (pages, v, i) = self.arena_stats();
        self.last_stats.with_arena(pages, v, i)
    }

    /// 检查给定目标区块集合是否均已进入本次绘制队列，或位于视锥之外（可剔除）。
    pub fn all_drawn_or_culled(&self, targets: &[[i32; 3]], frustum: &Frustum) -> bool {
        all_drawn_or_culled_in(&self.opaque_draw_set, targets, frustum)
    }
}

/// 基于哈希集合的 O(1) 可见/已绘判定，供 `all_drawn_or_culled` 与单元测试复用。
pub(super) fn all_drawn_or_culled_in(
    drawn: &HashSet<[i32; 3]>,
    targets: &[[i32; 3]],
    frustum: &Frustum,
) -> bool {
    targets.iter().all(|key| {
        let o = key.map(|v| (v * 16) as f32);
        !frustum.intersects_aabb(o, o.map(|v| v + 16.)) || drawn.contains(key)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};

    fn test_frustum() -> Frustum {
        let proj = Mat4::perspective_rh(70f32.to_radians(), 16.0 / 9.0, 0.1, 200.0);
        let view = Mat4::look_to_rh(Vec3::new(0.0, 8.0, 0.0), Vec3::Z, Vec3::Y);
        Frustum::from_view_proj(proj * view)
    }

    fn linear_reference(drawn: &[[i32; 3]], targets: &[[i32; 3]], frustum: &Frustum) -> bool {
        targets.iter().all(|key| {
            let o = key.map(|v| (v * 16) as f32);
            !frustum.intersects_aabb(o, o.map(|v| v + 16.)) || drawn.contains(key)
        })
    }

    #[test]
    fn all_drawn_or_culled_matches_linear_reference() {
        let frustum = test_frustum();
        let mut drawn_vec = Vec::new();
        for z in 1..6 {
            for x in -2..=2 {
                drawn_vec.push([x, 0, z]);
            }
        }
        let drawn_set: HashSet<_> = drawn_vec.iter().copied().collect();

        // 目标全部已绘或位于视锥背后。
        let ok_targets: Vec<[i32; 3]> = drawn_vec
            .iter()
            .copied()
            .chain([[0, 0, -5], [10, 0, -10]])
            .collect();
        assert_eq!(
            all_drawn_or_culled_in(&drawn_set, &ok_targets, &frustum),
            linear_reference(&drawn_vec, &ok_targets, &frustum)
        );
        assert!(all_drawn_or_culled_in(&drawn_set, &ok_targets, &frustum));

        // 视锥内缺少一个区块。
        let mut missing = ok_targets.clone();
        missing.push([0, 0, 7]);
        assert_eq!(
            all_drawn_or_culled_in(&drawn_set, &missing, &frustum),
            linear_reference(&drawn_vec, &missing, &frustum)
        );
        assert!(!all_drawn_or_culled_in(&drawn_set, &missing, &frustum));

        // 空目标集。
        assert_eq!(
            all_drawn_or_culled_in(&drawn_set, &[], &frustum),
            linear_reference(&drawn_vec, &[], &frustum)
        );
        assert!(all_drawn_or_culled_in(&drawn_set, &[], &frustum));
    }
}
