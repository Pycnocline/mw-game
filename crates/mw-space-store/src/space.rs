//! 单个空间的方块格子。
use mw_world::{
    coord, delta, BlockAccess, BlockId, BlockPos, Chunk, ChunkPos, Light, World, WorldEvent, AIR,
    CHUNK_SIZE,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 坐标三个分量的绝对值上限，超出的格子放不进去。
pub const LIMIT: i32 = 32_768;

/// 存档分页的边长，格。
const PAGE: i32 = 64;

/// 水平两个方向首尾相接的格子，例如大环。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wrap {
    x: i32,
    z: i32,
}

impl Wrap {
    /// 两个方向各多少格一圈。须是区块边长的正整数倍，且不超过 [`LIMIT`]，否则返回 `None`。
    #[must_use]
    pub fn new(x: u32, z: u32) -> Option<Self> {
        let fit = |n: u32| {
            let n = i32::try_from(n).ok()?;
            (n > 0 && n <= LIMIT && n % CHUNK_SIZE == 0).then_some(n)
        };
        Some(Self {
            x: fit(x)?,
            z: fit(z)?,
        })
    }

    /// 把坐标归到一圈以内。
    #[must_use]
    pub fn fold(self, p: BlockPos) -> BlockPos {
        BlockPos::new(
            p.x.rem_euclid(coord(self.x)),
            p.y,
            p.z.rem_euclid(coord(self.z)),
        )
    }

    pub(crate) fn sizes(self) -> [i32; 2] {
        [self.x, self.z]
    }

    /// 从写下的两个尺寸读回，全是 0 表示不相接。尺寸不对时返回 `None`。
    pub(crate) fn read(x: u32, z: u32) -> Option<Option<Self>> {
        match (x, z) {
            (0, 0) => Some(None),
            _ => Self::new(x, z).map(Some),
        }
    }
}

/// 一格方块的变化。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// 哪一格，已归到一圈以内。
    pub pos: BlockPos,
    /// 原来的方块。
    pub old: BlockId,
    /// 现在的方块。
    pub new: BlockId,
}

/// 一个空间某一刻的方块，见 [`Space::snapshot`]。
pub struct Snapshot(BTreeMap<ChunkPos, Arc<Chunk>>);

impl Snapshot {
    /// 某格的方块，没有的地方是空气。坐标要在一圈以内，不替调用方绕圈。
    #[must_use]
    pub fn get(&self, p: BlockPos) -> BlockId {
        let chunk = self.0.get(&p.chunk());
        chunk.map_or(AIR, |c| c.get(p.local()))
    }
}

/// 一个空间的全部方块和附加数据。
#[derive(Default)]
pub struct Space {
    pub(crate) world: World,
    pub(crate) wrap: Option<Wrap>,
    pub(crate) note: Vec<u8>,
    /// 各存档页的修订。
    pub(crate) pages: BTreeMap<[i32; 3], u64>,
    /// 写过但还没换修订的页。
    pub(crate) touched: BTreeSet<[i32; 3]>,
    /// 隔着接缝被改动波及的区块。世界只认识不绕圈的邻居，这部分自己记。
    seam: BTreeSet<ChunkPos>,
}

impl Space {
    pub(crate) fn new(wrap: Option<Wrap>) -> Self {
        Self {
            wrap,
            ..Self::default()
        }
    }

    /// 一个还没登记的首尾相接的空间，之后用 [`crate::Spaces::put`] 放进表里。
    #[must_use]
    pub fn looped(wrap: Wrap) -> Self {
        Self::new(Some(wrap))
    }

    /// 首尾相接的尺寸，普通空间为 `None`。
    #[must_use]
    pub fn wrap(&self) -> Option<Wrap> {
        self.wrap
    }

    /// 把坐标归到一圈以内。普通空间原样返回。
    #[must_use]
    pub fn normalize(&self, p: BlockPos) -> BlockPos {
        self.wrap.map_or(p, |w| w.fold(p))
    }

    fn normalize_chunk(&self, p: ChunkPos) -> ChunkPos {
        match self.wrap {
            Some(w) => ChunkPos::new(
                p.x.rem_euclid(coord(w.x / CHUNK_SIZE)),
                p.y,
                p.z.rem_euclid(coord(w.z / CHUNK_SIZE)),
            ),
            None => p,
        }
    }

    /// 某格的方块。没放过的地方是空气。
    #[must_use]
    pub fn get(&self, p: BlockPos) -> BlockId {
        self.world.block_or_air(self.normalize(p))
    }

    /// 放一格方块，返回原来的。坐标超出 [`LIMIT`] 时返回 `None`，不改动。
    pub fn set(&mut self, p: BlockPos, id: BlockId) -> Option<BlockId> {
        let p = self.normalize(p);
        if !in_limit(p) {
            return None;
        }
        if !self.world.is_loaded(p.chunk()) {
            if id == AIR {
                return Some(AIR);
            }
            self.world.insert_chunk(p.chunk(), Chunk::filled(AIR));
        }
        let old = self.world.set_block(p, id)?;
        if old != id {
            self.touched.insert(page_of(p));
            self.mark_seam(p);
        }
        Some(old)
    }

    /// 格子贴着接缝时，缝对面的区块也要重建，含棱角相邻的。
    fn mark_seam(&mut self, p: BlockPos) {
        let Some(w) = self.wrap else { return };
        if (1..coord(w.x - 1)).contains(&p.x) && (1..coord(w.z - 1)).contains(&p.z) {
            return;
        }
        for i in 0..27 {
            let near = p.offset([i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1]);
            self.seam.insert(self.normalize(near).chunk());
        }
    }

    /// 全部非空气的格子，按坐标升序。
    #[must_use]
    pub fn cells(&self) -> Vec<(BlockPos, BlockId)> {
        let mut out: Vec<(BlockPos, BlockId)> = self
            .chunks()
            .filter(|(_, chunk)| !chunk.is_empty())
            .flat_map(|(at, chunk)| {
                let solid = chunk.iter().filter(|(_, id)| *id != AIR);
                solid.map(move |(local, id)| {
                    (
                        at.origin()
                            .offset([local.x, local.y, local.z].map(i32::from)),
                        id,
                    )
                })
            })
            .collect();
        out.sort_by_key(|(p, _)| *p);
        out
    }

    /// 此刻全部方块的只读副本，和本体共用数据，空间再大也很快。
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        Snapshot(self.world.shared_chunks().collect())
    }

    /// 一格方块都没有。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.chunks().all(|(_, chunk)| chunk.is_empty())
    }

    /// 自上次取走以来的方块变化，按发生先后。读档不算变化。
    pub fn take_changes(&mut self) -> Vec<Change> {
        let events = self.world.drain_events().into_iter();
        events
            .filter_map(|e| match e {
                WorldEvent::BlockChanged { pos, old, new } => Some(Change { pos, old, new }),
                _ => None,
            })
            .collect()
    }

    /// 取走需要重建网格的区块。接缝两侧互为邻居，会一起给出。
    pub fn take_dirty(&mut self) -> Vec<ChunkPos> {
        let all: BTreeSet<ChunkPos> = self
            .world
            .take_dirty()
            .into_iter()
            .chain(std::mem::take(&mut self.seam))
            .collect();
        all.into_iter()
            .filter(|p| self.world.is_loaded(*p))
            .collect()
    }

    /// 附加数据：姿态、速度、进水量等，由使用者自己编码。
    #[must_use]
    pub fn note(&self) -> &[u8] {
        &self.note
    }

    /// 换掉附加数据。
    pub fn set_note(&mut self, note: Vec<u8>) {
        self.note = note;
    }

    pub(crate) fn chunks(&self) -> impl Iterator<Item = (ChunkPos, &Chunk)> {
        let loaded = self.world.loaded();
        loaded.filter_map(|p| Some((p, self.world.chunk(p)?)))
    }
}

/// 建网格用的只读视图：坐标自动归位，跨过接缝照样连着。
impl BlockAccess for Space {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        Some(self.get(pos))
    }

    fn light(&self, pos: BlockPos) -> Light {
        self.world.light(self.normalize(pos))
    }

    fn cut_faces(&self, pos: BlockPos) -> u8 {
        self.world.cut_faces(self.normalize(pos))
    }

    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.world.chunk(self.normalize_chunk(pos))
    }

    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        self.chunk_ref(pos).is_none_or(Chunk::is_empty)
    }
}

pub(crate) fn in_limit(p: BlockPos) -> bool {
    [p.x, p.y, p.z]
        .iter()
        .all(|v| (coord(-LIMIT)..coord(LIMIT)).contains(v))
}

/// 该格属于哪一存档页。空间最大 ±[`LIMIT`] 格，页号用 32 位就够。
pub(crate) fn page_of(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z].map(|v| delta(v.div_euclid(coord(PAGE)), 0))
}
