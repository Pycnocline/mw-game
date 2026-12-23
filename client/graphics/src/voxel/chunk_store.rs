//! Chunk storage inside the renderer: upload by revision, removal, counts.
use super::arena::{Arena, Slice};
use super::chunk_table::GpuChunk;
use super::facing::{self, FaceGroups};
use super::layers::LayerTable;
use super::movers::Which;
use super::quads::quads;
use super::shadow_cache::ShadowCache;
use super::stats::VoxelStats;
use super::water::Liquids;
use super::VoxelRenderer;
use mw_scene::voxel::{ChunkMesh, Frustum, MeshPart};
use std::borrow::Cow;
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

/// 半透明部分，水排在最前面。
fn upload_part(
    arena: &mut Arena,
    device: &Device,
    queue: &Queue,
    part: &MeshPart,
    (liquids, layers): (&Liquids, &LayerTable),
) -> Option<Slice> {
    (part.is_valid() && !part.is_empty()).then(|| {
        // 一个区块里不再逐面排远近。人多半从水上往下看，水先画，冰和玻璃才不会被水盖住。
        // 最高档另有通道，不受这里的先后影响。
        let mut faces: Vec<[u32; 4]> = quads(part).collect();
        faces.sort_by_key(|q| !liquids.is_wet(&part.vertices[q[0] as usize], layers));
        let order: Vec<u32> = faces.into_iter().flatten().collect();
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

/// 归还区块在不透明、半透明两个大缓冲里占的区间。
pub(super) fn release([opaque, translucent]: [&mut Arena; 2], chunk: &GpuChunk) {
    if let Some(s) = &chunk.opaque {
        opaque.free(s);
    }
    if let Some(s) = &chunk.translucent {
        translucent.free(s);
    }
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

    /// 告诉渲染器哪些贴图是透明液体的，要在上传网格之前说。
    pub fn know_liquids(&mut self, tiles: &[u16]) {
        self.water.liquids.know(tiles, &self.layers);
    }

    /// Adds or replaces chunks whose revision changed; unchanged ones are skipped.
    pub fn upload(&mut self, device: &Device, meshes: &[ChunkMesh]) {
        for m in meshes {
            let Some(key) = self.origin.try_chunk(m.key) else {
                continue;
            };
            let same = |c: &GpuChunk| c.revision == m.revision;
            if self.chunks.get(&key).is_some_and(same) {
                continue;
            }
            self.free_slices(key);
            self.water.levels.learn(key, &m.translucent);
            let chunk = self.store(device, m);
            self.chunks.insert(key, chunk);
            self.shadow_changed(ChunkChange::Uploaded(key));
        }
    }

    /// 把一个区块的网格放进大缓冲，还没有登记进任何区块表。
    pub(super) fn store(&mut self, device: &Device, m: &ChunkMesh) -> GpuChunk {
        self.water.liquids.learn(&m.translucent, &self.layers);
        let (queue, layers) = (&self.queue, &self.layers);
        let (opaque, faces) =
            upload_opaque(&mut self.arena, device, queue, &m.opaque, layers).unzip();
        GpuChunk {
            revision: m.revision,
            opaque,
            faces: faces.unwrap_or_default(),
            translucent: upload_part(
                &mut self.translucent_arena,
                device,
                queue,
                &m.translucent,
                (&self.water.liquids, layers),
            ),
            sheets: self.water.liquids.sort(&m.translucent, layers),
            lamps: m.lamps.clone(),
        }
    }

    /// 归还这个区块占用的网格区间；表项留给调用方替换或删除。
    fn free_slices(&mut self, key: [i32; 3]) {
        if let Some(c) = self.chunks.get(&key) {
            release([&mut self.arena, &mut self.translucent_arena], c);
        }
    }

    pub fn remove(&mut self, key: [i64; 3]) {
        if let Some(local) = self.origin.try_chunk(key) {
            self.remove_local(local);
        }
    }

    fn remove_local(&mut self, key: [i32; 3]) {
        self.free_slices(key);
        self.water.levels.forget(&key);
        if self.chunks.remove(&key).is_some() {
            self.shadow_changed(ChunkChange::Removed(key));
        }
    }

    /// Replaces all dynamic models (dropped items and actors) using the 3-slot
    /// dynamic ring buffer; drawn in a single merged call without touching terrain chunks.
    pub fn set_dynamic(&mut self, device: &Device, meshes: &[ChunkMesh]) {
        let meshes = self.near_origin(meshes);
        self.dynamic
            .upload(device, &self.queue, &meshes, &self.layers);
        self.reflect(Which::Seen, &meshes);
    }

    /// 替换主画面里看不见、但要投影子和出现在倒影里的模型。
    pub fn set_unseen(&mut self, device: &Device, meshes: &[ChunkMesh]) {
        let meshes = self.near_origin(meshes);
        self.unseen
            .upload(device, &self.queue, &meshes, &self.layers);
        self.reflect(Which::Unseen, &meshes);
    }

    /// 只有最高档的反光面会找会动的模型。
    fn reflect(&mut self, which: Which, meshes: &[ChunkMesh]) {
        if self.caps().deferred {
            self.movers.take(which, meshes, &self.layers);
        }
    }

    /// 把网格挪到渲染原点附近的坐标里。
    fn near_origin<'m>(&self, meshes: &'m [ChunkMesh]) -> Cow<'m, [ChunkMesh]> {
        if self.origin == Default::default() {
            return Cow::Borrowed(meshes);
        }
        let moved = |m: &ChunkMesh| {
            let key = self.origin.try_chunk(m.key)?.map(i64::from);
            Some(ChunkMesh { key, ..m.clone() })
        };
        meshes.iter().filter_map(moved).collect()
    }

    pub fn clear(&mut self) {
        let keys: Vec<_> = self.chunks.keys().to_vec();
        for k in keys {
            self.remove_local(k);
        }
        self.clear_spaces();
        self.dynamic.clear();
        self.unseen.clear();
        self.movers.clear();
        self.parts.clear();
        self.sky_override = None;
        self.shadow_changed(ChunkChange::Cleared);
    }

    /// 正在显示体素世界。飞得很高时周围一块网格也没有，天空仍归这里画。
    pub fn has_chunks(&self) -> bool {
        let still = self.chunks.is_empty() && self.spaces.all.is_empty();
        !still || self.sky_override.is_some() || self.dynamic.has_draw() || self.parts.draws() > 0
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
    pub fn has_uploaded_chunk(&self, key: [i64; 3]) -> bool {
        self.origin
            .try_chunk(key)
            .is_some_and(|local| self.chunks.get(&local).is_some())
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
    pub fn all_drawn_or_culled(&self, targets: &[[i64; 3]], frustum: &Frustum) -> bool {
        let keys = self.chunks.keys();
        let drawn = self
            .selection
            .slots()
            .filter_map(|slot| keys.get(slot as usize).copied())
            .map(|key| self.origin.world_chunk(key))
            .collect();
        all_drawn_or_culled_in(&drawn, targets, frustum)
    }
}

/// 基于哈希集合的 O(1) 可见/已绘判定，供 `all_drawn_or_culled` 与单元测试复用。
pub(super) fn all_drawn_or_culled_in(
    drawn: &HashSet<[i64; 3]>,
    targets: &[[i64; 3]],
    frustum: &Frustum,
) -> bool {
    targets.iter().all(|key| {
        let o = key.map(|v| (v as f64 * 16.) as f32);
        !frustum.intersects_aabb(o, o.map(|v| v + 16.)) || drawn.contains(key)
    })
}

#[cfg(test)]
mod tests;
