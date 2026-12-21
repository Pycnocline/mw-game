//! 世界：区块表、方块读写、变更事件和待重建网格的区块集合。

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE, CHUNK_VOLUME};

/// 只读查询。未加载区块返回 `None`，调用方自行决定如何处理。
pub trait BlockAccess {
    fn block(&self, pos: BlockPos) -> Option<BlockId>;

    /// 该格的光照。默认实现视为全天光、无方块光，供不带光照的世界使用。
    fn light(&self, _pos: BlockPos) -> Light {
        Light { sky: 15, block: 0 }
    }

    /// 该格断开的连接面，第 i 位对应 `Face::ALL[i]`。见 [`World::set_cut`]。
    fn cut_faces(&self, _pos: BlockPos) -> u8 {
        0
    }

    /// 返回指定区块的只读引用（用于调色板剪枝与邻域批量拷贝）；未加载或不支持时返回 `None`。
    /// 覆写 [`BlockAccess::block`] 的实现必须一并覆写此方法与 [`BlockAccess::is_uniform_air`]，
    /// 避免快路径与 `block()` 语义不一致。
    fn chunk_ref(&self, _pos: ChunkPos) -> Option<&Chunk> {
        None
    }

    /// 返回指定区块的光照数组引用（用于邻域批量拷贝）；无光照或不支持时返回 `None`。
    /// 覆写 [`BlockAccess::light`] 的实现建议一并覆写此方法以保持快路径一致。
    fn light_ref(&self, _pos: ChunkPos) -> Option<&[u8; CHUNK_VOLUME]> {
        None
    }

    /// 该区块是否整体视作空气（粗网格接缝视图可覆写此快路径）。
    /// 覆写 [`BlockAccess::block`] 的实现必须一并覆写 [`BlockAccess::chunk_ref`] 与此方法。
    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        self.chunk_ref(pos).is_some_and(Chunk::is_empty)
    }
}

/// 一格的光照，各 0..=15。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Light {
    pub sky: u8,
    pub block: u8,
}

/// 一个区块的光照，每格一字节：高四位天光，低四位方块光，下标同 [`crate::LocalPos::index`]。
pub type LightData = Box<[u8; CHUNK_VOLUME]>;

/// 世界发出的事件，按发生顺序由 [`World::drain_events`] 取走。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldEvent {
    BlockChanged {
        pos: BlockPos,
        old: BlockId,
        new: BlockId,
    },
    ChunkLoaded(ChunkPos),
    ChunkUnloaded(ChunkPos),
}

/// 单个世界。同一时刻只应有一个写入者，见运行架构。
#[derive(Default)]
pub struct World {
    /// 区块用 `Arc` 存放：后台任务的快照共享同一份数据，主线程写入时才按需复制（写时复制）。
    pub(crate) chunks: HashMap<ChunkPos, Arc<Chunk>>,
    events: Vec<WorldEvent>,
    pub(crate) dirty: BTreeSet<ChunkPos>,
    pub(crate) light: HashMap<ChunkPos, Arc<[u8; CHUNK_VOLUME]>>,
    pub(crate) light_dirty: BTreeSet<ChunkPos>,
    pub(crate) light_rev: HashMap<ChunkPos, u64>,
    /// 区块最近一次参与光照计算时的方块内容。与现状逐格比较可得出自那以后的编辑，
    /// 供增量光照使用；没有记录的区块（新放入、边界光照待重算）只能整体重算。
    pub(crate) lit: HashMap<ChunkPos, Arc<Chunk>>,
    modified: BTreeSet<ChunkPos>,
    pub(crate) cuts: HashMap<ChunkPos, crate::links::ChunkCuts>,
    edit_check: Option<Box<dyn Fn(BlockPos) -> bool + Send + Sync>>,
    pub(crate) rev_counter: u64,
}

impl BlockAccess for World {
    fn cut_faces(&self, pos: BlockPos) -> u8 {
        crate::links::lookup(self.cuts.get(&pos.chunk()), pos)
    }

    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.chunks.get(&pos.chunk()).map(|c| c.get(pos.local()))
    }

    fn light(&self, pos: BlockPos) -> Light {
        match self.light.get(&pos.chunk()) {
            Some(d) => {
                let v = d[pos.local().index()];
                Light {
                    sky: v >> 4,
                    block: v & 15,
                }
            }
            None => Light::default(),
        }
    }

    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos).map(|c| &**c)
    }

    fn light_ref(&self, pos: ChunkPos) -> Option<&[u8; CHUNK_VOLUME]> {
        self.light.get(&pos).map(|d| &**d)
    }
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_loaded(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos).map(|c| &**c)
    }

    pub(crate) fn chunk_arc(&self, pos: ChunkPos) -> Option<&Arc<Chunk>> {
        self.chunks.get(&pos)
    }

    pub fn loaded_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn loaded(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.chunks.keys().copied()
    }

    /// 方块查询，未加载按空气处理。
    pub fn block_or_air(&self, pos: BlockPos) -> BlockId {
        self.block(pos).unwrap_or(AIR)
    }

    /// 为有外部状态的方块安装宿主检查。拒绝替换时两种写入口都返回 None，不发事件。
    pub fn set_edit_check(&mut self, check: impl Fn(BlockPos) -> bool + Send + Sync + 'static) {
        self.edit_check = Some(Box::new(check));
    }

    fn write_block(
        &mut self,
        pos: BlockPos,
        id: BlockId,
        light_if: impl FnOnce(BlockId, BlockId) -> bool,
    ) -> Option<BlockId> {
        let chunk = self.chunks.get_mut(&pos.chunk())?;
        let prev = chunk.get(pos.local());
        if prev != AIR && prev != id && self.edit_check.as_ref().is_some_and(|check| !check(pos)) {
            return None;
        }
        let old = Arc::make_mut(chunk).set(pos.local(), id);
        if old != id {
            self.events
                .push(WorldEvent::BlockChanged { pos, old, new: id });
            self.set_cut(pos, 0);
            self.mark_dirty_around(pos);
            if light_if(old, id) {
                self.light_dirty.insert(pos.chunk());
                self.bump_light_revision(pos.chunk());
            }
            self.modified.insert(pos.chunk());
        }
        Some(old)
    }

    /// 写入方块，返回旧值。区块未加载时返回 `None` 且不改动。
    /// 内容变化时发出事件，并标记本区块及贴边的相邻区块需要重建网格。
    pub fn set_block(&mut self, pos: BlockPos, id: BlockId) -> Option<BlockId> {
        self.write_block(pos, id, |_, _| true)
    }

    /// 按注册表光学属性精确标脏并写入方块，返回旧值。区块未加载时返回 `None` 且不改动。
    /// 内容变化时始终发出事件、标网格脏并记录修改；仅当 `(is_opaque, emission, light_filter)`
    /// 三者任一变化时，才标记光照脏并递增光照修订号。
    pub fn set_block_with(
        &mut self,
        pos: BlockPos,
        id: BlockId,
        registry: &dyn BlockRegistry,
    ) -> Option<BlockId> {
        self.write_block(pos, id, |old, new| {
            let opt = |b| {
                (
                    registry.is_opaque(b),
                    registry.emission(b),
                    registry.light_filter(b),
                )
            };
            opt(old) != opt(new)
        })
    }

    /// 放入整块区块（新生成或从存档读出）。同一位置已有区块时替换。
    pub fn insert_chunk(&mut self, pos: ChunkPos, chunk: Chunk) {
        self.chunks.insert(pos, Arc::new(chunk));
        self.lit.remove(&pos);
        self.bump_light_revision(pos);
        self.events.push(WorldEvent::ChunkLoaded(pos));
        self.dirty.insert(pos);
        self.light_dirty.insert(pos);
        // 新区块会改变邻居边界的遮挡和环境遮蔽，棱角相邻的区块也采样到它，全部需重建。
        for n in pos.neighbors26() {
            if self.chunks.contains_key(&n) {
                self.dirty.insert(n);
            }
        }
    }

    /// 移出区块并交还内容，供调用方保存。
    pub fn remove_chunk(&mut self, pos: ChunkPos) -> Option<Chunk> {
        let chunk = self.chunks.remove(&pos)?;
        self.events.push(WorldEvent::ChunkUnloaded(pos));
        self.dirty.remove(&pos);
        self.light.remove(&pos);
        self.light_rev.remove(&pos);
        self.lit.remove(&pos);
        self.modified.remove(&pos);
        self.light_dirty.remove(&pos);
        // 邻居失去这个区块的光，需要重算。
        for f in Face::ALL {
            let n = pos.neighbor(f);
            self.mark_light_dirty(n);
        }
        // 没有快照还抓着它就直接拿走，否则复制一份。
        Some(Arc::try_unwrap(chunk).unwrap_or_else(|shared| (*shared).clone()))
    }

    pub(crate) fn mark_dirty_around(&mut self, pos: BlockPos) {
        let c = pos.chunk();
        self.dirty.insert(c);
        let l = pos.local();
        // 每个轴上：落在区块边缘的方块，其环境遮蔽会被该方向上的邻居区块采样到。
        let reach = |v: u8| -> Vec<i32> {
            let mut r = vec![0];
            if v == 0 {
                r.push(-1);
            } else if v as i32 == CHUNK_SIZE - 1 {
                r.push(1);
            }
            r
        };
        for dx in reach(l.x) {
            for dy in reach(l.y) {
                for dz in reach(l.z) {
                    let n = ChunkPos::new(c.x + dx, c.y + dy, c.z + dz);
                    if n != c && self.chunks.contains_key(&n) {
                        self.dirty.insert(n);
                    }
                }
            }
        }
    }

    /// 把全部已加载区块里的方块编号按 `remap` 换算（读档后、世界开始使用前调用）。
    pub fn remap_blocks(&mut self, remap: &crate::names::IdRemap) {
        for c in self.chunks.values_mut() {
            Arc::make_mut(c).remap_blocks(|b| remap.apply(b));
        }
        self.lit.clear();
        self.dirty.extend(self.chunks.keys().copied());
        self.light_dirty.extend(self.chunks.keys().copied());
    }

    /// 在不影响下一帧事件分派的前提下，查看尚未交给宿主的变更。
    pub fn pending_events(&self) -> &[WorldEvent] {
        &self.events
    }

    /// 取走累积的事件。
    pub fn drain_events(&mut self) -> Vec<WorldEvent> {
        std::mem::take(&mut self.events)
    }

    /// 自上次取走以来被 [`World::set_block`] 改过的已加载区块，供存档用。
    /// 放入或移出区块不算改动；区块被移出时从集合里去掉，要保存请先取走。
    pub fn take_modified(&mut self) -> Vec<ChunkPos> {
        std::mem::take(&mut self.modified).into_iter().collect()
    }

    /// 区块自上次取走以来是否被改过。
    pub fn is_modified(&self, pos: ChunkPos) -> bool {
        self.modified.contains(&pos)
    }

    /// 取走需要重建网格的区块，按坐标排序，结果与处理顺序无关。
    pub fn take_dirty(&mut self) -> Vec<ChunkPos> {
        std::mem::take(&mut self.dirty).into_iter().collect()
    }
}
