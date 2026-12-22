//! Chunk storage inside the renderer: upload by revision, removal, counts.
use super::arena::{Arena, Slice};
use super::chunk_table::GpuChunk;
use super::facing::{self, FaceGroups};
use super::layers::LayerTable;
use super::quads::quads;
use super::shadow_cache::ShadowCache;
use super::stats::VoxelStats;
use super::VoxelRenderer;
use mw_scene::voxel::{ChunkMesh, Frustum, MeshPart};
use std::collections::HashSet;
use wgpu::*;

/// 区块存储变更事件，统一路由到阴影缓存置脏逻辑。
#[derive(Clone, Copy)]
pub(super) enum ChunkChange {
    Uploaded([i32; 3]),
    Removed([i32; 3]),
    Cleared,
}

pub(super) fn apply_shadow_invalidation(cache: &mut ShadowCache, change: ChunkChange) {
    match change {
        ChunkChange::Uploaded(key) | ChunkChange::Removed(key) => cache.mark_chunk_changed(key),
        ChunkChange::Cleared => cache.mark_all_dirty(),
    }
}

fn upload_part(
    arena: &mut Arena,
    device: &Device,
    queue: &Queue,
    part: &MeshPart,
    layers: &LayerTable,
) -> Option<Slice> {
    (part.is_valid() && !part.is_empty()).then(|| {
        let order: Vec<u32> = quads(part).flatten().collect();
        arena.alloc(device, queue, &pack(part, &order, layers))
    })
}

/// 不透明部分先按面朝向排好再上传。
fn upload_opaque(
    arena: &mut Arena,
    device: &Device,
    queue: &Queue,
    part: &MeshPart,
    layers: &LayerTable,
) -> Option<(Slice, FaceGroups)> {
    (part.is_valid() && !part.is_empty()).then(|| {
        let (order, faces) = facing::arrange(part);
        (
            arena.alloc(device, queue, &pack(part, &order, layers)),
            faces,
        )
    })
}

/// 按 `order` 里的顶点号依次打包。
fn pack(part: &MeshPart, order: &[u32], layers: &LayerTable) -> Vec<u8> {
    layers.pack(order.iter().map(|&i| &part.vertices[i as usize]))
}

impl VoxelRenderer {
    /// 近处、远处两张阴影图各自判断要不要重画。
    fn shadow_changed(&mut self, change: ChunkChange) {
        for layer in &mut self.casters {
            apply_shadow_invalidation(&mut layer.cache, change);
        }
    }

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
            self.free_slices(m.key);
            self.water.liquids.learn(&m.translucent, &self.layers);
            let (opaque, faces) = upload_opaque(
                &mut self.arena,
                device,
                &self.queue,
                &m.opaque,
                &self.layers,
            )
            .unzip();
            let chunk = GpuChunk {
                revision: m.revision,
                opaque,
                faces: faces.unwrap_or_default(),
                translucent: upload_part(
                    &mut self.translucent_arena,
                    device,
                    &self.queue,
                    &m.translucent,
                    &self.layers,
                ),
            };
            self.chunks.insert(m.key, chunk);
            self.shadow_changed(ChunkChange::Uploaded(m.key));
        }
    }

    /// 归还这个区块占用的网格区间；表项留给调用方替换或删除。
    fn free_slices(&mut self, key: [i32; 3]) {
        if let Some(c) = self.chunks.get(&key) {
            if let Some(s) = &c.opaque {
                self.arena.free(s);
            }
            if let Some(s) = &c.translucent {
                self.translucent_arena.free(s);
            }
        }
    }

    pub fn remove(&mut self, key: [i32; 3]) {
        self.free_slices(key);
        if self.chunks.remove(&key).is_some() {
            self.shadow_changed(ChunkChange::Removed(key));
        }
    }

    /// Replaces all dynamic models (dropped items and actors) using the 3-slot
    /// dynamic ring buffer; drawn in a single merged call without touching terrain chunks.
    pub fn set_dynamic(&mut self, device: &Device, meshes: &[ChunkMesh]) {
        self.dynamic
            .upload(device, &self.queue, meshes, &self.layers);
    }

    pub fn clear(&mut self) {
        let keys: Vec<_> = self.chunks.keys().to_vec();
        for k in keys {
            self.remove(k);
        }
        self.dynamic.clear();
        self.parts.clear();
        self.shadow_changed(ChunkChange::Cleared);
    }

    pub fn has_chunks(&self) -> bool {
        !self.chunks.is_empty() || self.dynamic.has_draw() || self.parts.draws() > 0
    }

    /// Arena pages and vertices in use, for diagnostics.
    pub fn arena_stats(&self) -> (usize, u32) {
        (
            self.arena.pages() + self.translucent_arena.pages(),
            self.arena.used() + self.translucent_arena.used(),
        )
    }

    /// 不透明和半透明区块网格页各自的占用。
    pub fn page_use(&self) -> [crate::PageUse; 2] {
        [self.arena.usage(), self.translucent_arena.usage()]
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// 已上传到 GPU 的地形区块数。
    pub fn uploaded_chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// 指定区块坐标是否已上传地形网格。
    pub fn has_uploaded_chunk(&self, key: [i32; 3]) -> bool {
        self.chunks.get(&key).is_some()
    }

    /// 返回上一帧的体素渲染统计结果（`draw` 尚未执行时读到的是上一帧数据），并刷新当前实时 `Arena` 页数与占用。
    pub fn voxel_stats(&self) -> VoxelStats {
        let (pages, vertices) = self.arena_stats();
        self.last_stats.with_arena(pages, vertices)
    }

    /// 上一次 `prepare` 的剔除、排序、批计划、写缓冲耗时。
    pub fn prepare_times(&self) -> [std::time::Duration; 4] {
        self.prepare_times
    }

    /// 检查给定目标区块集合是否均已进入本次绘制队列，或位于视锥之外（可剔除）。
    /// 每次现建集合，供基准核对用；在 `draw` 之后、下一次增删区块之前调用。
    pub fn all_drawn_or_culled(&self, targets: &[[i32; 3]], frustum: &Frustum) -> bool {
        let keys = self.chunks.keys();
        let drawn = self
            .selection
            .slots()
            .filter_map(|slot| keys.get(slot as usize).copied())
            .collect();
        all_drawn_or_culled_in(&drawn, targets, frustum)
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

    #[test]
    fn upload_remove_clear_wiring_invalidates_shadow_cache() {
        let mut cache = ShadowCache::default();
        let eye = Vec3::new(8.0, 64.0, 8.0);
        let sun = Vec3::new(0.2, 0.95, 0.1).normalize();
        let vp = |e: Vec3, _s: Vec3| Mat4::from_translation(e);

        assert!(cache.update(true, false, eye, sun, vp).0);
        assert_eq!(cache.redraws(), 1);

        // 范围外上传不置脏。
        apply_shadow_invalidation(&mut cache, ChunkChange::Uploaded([20, 4, 20]));
        assert!(!cache.update(true, false, eye, sun, vp).0);
        assert_eq!(cache.redraws(), 1);

        // 范围内上传触发置脏重绘。
        apply_shadow_invalidation(&mut cache, ChunkChange::Uploaded([1, 4, 0]));
        assert!(cache.update(true, false, eye, sun, vp).0);
        assert_eq!(cache.redraws(), 2);

        // 范围内移除触发置脏重绘。
        apply_shadow_invalidation(&mut cache, ChunkChange::Removed([1, 4, 0]));
        assert!(cache.update(true, false, eye, sun, vp).0);
        assert_eq!(cache.redraws(), 3);

        // clear() 全量置脏重绘。
        apply_shadow_invalidation(&mut cache, ChunkChange::Cleared);
        assert!(cache.update(true, false, eye, sun, vp).0);
        assert_eq!(cache.redraws(), 4);
    }
}
