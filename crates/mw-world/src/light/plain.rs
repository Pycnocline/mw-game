//! 不必泛洪就能确定光照的区块：全由不透明方块填满的全黑，开阔天空下整块空气的全满。
//!
//! 初次加载时大部分区块属于这两类，逐个泛洪 3×3×3 区块范围会让光照远远落在网格后面。

use std::sync::{Arc, LazyLock};

use super::spread;
use crate::block::{BlockId, BlockRegistry};
use crate::chunk::Chunk;
use crate::coords::{ChunkPos, Face, LocalPos, CHUNK_SIZE, CHUNK_VOLUME};
use crate::world::World;

/// 满天光、无方块光。
const OPEN: u8 = 0xF0;
static DARK_CELLS: LazyLock<Arc<[u8; CHUNK_VOLUME]>> =
    LazyLock::new(|| Arc::new([0; CHUNK_VOLUME]));
static OPEN_CELLS: LazyLock<Arc<[u8; CHUNK_VOLUME]>> =
    LazyLock::new(|| Arc::new([OPEN; CHUNK_VOLUME]));

/// [`World::settle_plain_light`] 的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlainLight {
    /// 光照已写好，这个区块不用再算。
    Settled,
    /// 只差正上方区块的光照，等它算好再试。
    Waiting,
    /// 不属于这两类，要正常计算。
    No,
}

/// 每一格都不透明也不发光。
fn solid_dark(chunk: &Chunk, registry: &dyn BlockRegistry) -> bool {
    let dark = |id: BlockId| registry.is_opaque(id) && registry.emission(id) == 0;
    chunk.present().all(dark)
}

impl World {
    /// 尝试不经泛洪写好 `pos` 的光照，结果与正常计算逐格相同。
    ///
    /// 写入后会受影响的相邻区块自动标为待重算。调用方须保证没有以附近区块（每轴相距 2 以内）
    /// 为中心的计算正在后台进行，否则那份结果会因修订号变化而作废。
    pub fn settle_plain_light(
        &mut self,
        pos: ChunkPos,
        registry: &dyn BlockRegistry,
    ) -> PlainLight {
        let Some(chunk) = self.chunk(pos) else {
            return PlainLight::No;
        };
        if solid_dark(chunk, registry) {
            // 此前有光从这里传出去过（区块被替换），四周都要重算。
            if self
                .light
                .get(&pos)
                .is_some_and(|l| l.iter().any(|&v| v != 0))
            {
                return PlainLight::No;
            }
            self.settle(pos, &DARK_CELLS);
            // 缺区块时下方按开阔天空算过，现在被挡住了；其余方向缺区块与实心等效。
            let below = pos.neighbor(Face::NegY);
            let shaded = |c: &Chunk| !solid_dark(c, registry);
            if self.light.contains_key(&below) && self.chunk(below).is_some_and(shaded) {
                self.mark_light_dirty(below);
            }
            return PlainLight::Settled;
        }
        let clear = |id| {
            !registry.is_opaque(id) && registry.emission(id) == 0 && registry.light_filter(id) == 0
        };
        if !chunk.uniform().is_some_and(clear) {
            return PlainLight::No;
        }
        // 留着旧的方块光：光源刚撤走，四周可能也有残光，要整区重算才能一起清掉。
        let lamplit = |l: &Arc<[u8; CHUNK_VOLUME]>| l.iter().any(|&v| v & 15 != 0);
        if self.light.get(&pos).is_some_and(lamplit) {
            return PlainLight::No;
        }
        let above = pos.neighbor(Face::PosY);
        if self.is_loaded(above) {
            if !self.light_settled(above) {
                return PlainLight::Waiting;
            }
            match self.light.get(&above) {
                None => return PlainLight::Waiting,
                // 底层（下标最低的 256 格）天光要全满。
                Some(l) if l[..256].iter().any(|v| v >> 4 != 15) => return PlainLight::No,
                Some(_) => {}
            }
        }
        // 方块光最多传 15 格，周围一圈区块里没有发光方块就传不到这里。
        let emits = |c: &Chunk| c.present().any(|b| registry.emission(b) > 0);
        let near = pos.neighbors26();
        if near.iter().any(|&n| self.chunk(n).is_some_and(emits)) {
            return PlainLight::No;
        }
        let changed = self
            .light
            .get(&pos)
            .is_none_or(|l| l.iter().any(|&v| v != OPEN));
        self.settle(pos, &OPEN_CELLS);
        if changed {
            self.mark_mesh_dirty(pos);
            near.into_iter().for_each(|n| self.mark_mesh_dirty(n));
        }
        for f in Face::ALL {
            let n = pos.neighbor(f);
            if f != Face::PosY && self.gains_from_open(n, f, registry) {
                self.mark_light_dirty(n);
            }
        }
        PlainLight::Settled
    }

    fn settle(&mut self, pos: ChunkPos, cells: &Arc<[u8; CHUNK_VOLUME]>) {
        if self.light.get(&pos).is_none_or(|old| old != cells) {
            self.bump_light_revision(pos);
        }
        self.light.insert(pos, Arc::clone(cells));
        self.refresh_lit(pos, true);
    }

    /// 已算过光照的区块 `n`，贴着 `f` 反方向那块满天光的一层里，是否有格子会因此变亮。
    fn gains_from_open(&self, n: ChunkPos, f: Face, registry: &dyn BlockRegistry) -> bool {
        let (Some(chunk), Some(light)) = (self.chunk(n), self.light.get(&n)) else {
            return false;
        };
        if solid_dark(chunk, registry) || Arc::ptr_eq(light, &OPEN_CELLS) {
            return false;
        }
        let d = f.normal();
        let axis = (0..3).find(|&a| d[a] != 0).expect("面有一个法线轴");
        let layer = if d[axis] > 0 { 0 } else { CHUNK_SIZE - 1 };
        (0..CHUNK_SIZE * CHUNK_SIZE).any(|i| {
            let mut c = [0; 3];
            (c[axis], c[(axis + 1) % 3], c[(axis + 2) % 3]) =
                (layer, i / CHUNK_SIZE, i % CHUNK_SIZE);
            let p = LocalPos::new(c[0] as u8, c[1] as u8, c[2] as u8);
            let id = chunk.get(p);
            let reach = spread(15, true, f == Face::NegY, registry.light_filter(id));
            !registry.is_opaque(id) && reach > light[p.index()] >> 4
        })
    }
}
