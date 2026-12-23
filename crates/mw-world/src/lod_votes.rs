//! 每个粗格画成什么方块：先投票，投出空气的再看有没有树干、树冠下的空隙和细长结构要补。

use crate::block::{BlockId, AIR};
use crate::coords::{BlockPos, LocalPos, CHUNK_SIZE};
use crate::lod_lid;
use crate::lod_near::{trait_bit as bit, Near};
use mw_coord::{coord, Coord};

/// 树冠下面最多补几格柱子。
const CROWN_PILLAR: i32 = 2;

/// 投票结果，和格里看得见的方块数。
type Vote = (BlockId, u32);

/// 一次网格生成里已算出的粗格。每个粗格会被它自己和六个邻居反复查询。
///
/// 存放区块内的粗格和外扩一圈；上方再多两层，补柱时要看树冠。
pub(crate) struct Votes<'a> {
    near: &'a Near<'a>,
    step: i32,
    /// 存放范围的低角（粗格坐标）与水平边长。
    low: [Coord; 3],
    side: usize,
    /// 补柱之后的代表方块。
    cells: Vec<Option<BlockId>>,
    /// 只投票、不补柱的结果。
    raw: Vec<Option<Vote>>,
    /// 投票时的计票：方块、格数、最高出现在哪层。留着重用，不必每格分配。
    tally: Vec<(BlockId, u32, i32)>,
}

impl<'a> Votes<'a> {
    /// `base` 是区块原点所在的粗格。
    pub(crate) fn new(near: &'a Near<'a>, step: i32, base: [Coord; 3]) -> Votes<'a> {
        let side = (CHUNK_SIZE / step) as usize + 2;
        let room = side * side * (side + CROWN_PILLAR as usize);
        Votes {
            near,
            step,
            low: base.map(|b| b - 1),
            side,
            cells: vec![None; room],
            raw: vec![None; room],
            tally: Vec::with_capacity(8),
        }
    }

    fn index(&self, cell: [Coord; 3]) -> usize {
        let [x, y, z]: [usize; 3] = std::array::from_fn(|a| (cell[a] - self.low[a]) as usize);
        debug_assert!(x < self.side && z < self.side, "粗格超出存放范围");
        (y * self.side + z) * self.side + x
    }

    /// 粗格的代表方块：先投票；投出空气时，若正上方不远处是随风摆动的植被（树冠），
    /// 就用它代替，让树冠下面补出一根柱子，而不是悬在半空。柱子最多补 [`CROWN_PILLAR`] 格。
    pub(crate) fn cell(&mut self, cell: [Coord; 3]) -> BlockId {
        let at = self.index(cell);
        if let Some(id) = self.cells[at] {
            return id;
        }
        let id = self.pillar_or_vote(cell);
        self.cells[at] = Some(id);
        id
    }

    fn pillar_or_vote(&mut self, cell: [Coord; 3]) -> BlockId {
        let (near, step) = (self.near, self.step);
        let (id, filled) = self.raw_vote(cell);
        if id != AIR {
            return id;
        }
        if let Some(trunk) = crate::lod_trunk::under_crown(step, near, cell) {
            return trunk;
        }
        for up in 1..=CROWN_PILLAR {
            let (above, _) = self.raw_vote([cell[0], cell[1] + coord(up), cell[2]]);
            if above == AIR {
                continue;
            }
            if near.registry.is_waving(above) {
                return above;
            }
            break;
        }
        // 贯穿整格的至少有一条边那么多块，空格子不用细看。
        let worth = filled >= step as u32;
        let thin = worth.then(|| crate::lod_thin::within(step, near, cell));
        thin.flatten().unwrap_or(AIR)
    }

    fn raw_vote(&mut self, cell: [Coord; 3]) -> Vote {
        let at = self.index(cell);
        if let Some(vote) = self.raw[at] {
            return vote;
        }
        let vote = self.vote(cell);
        self.raw[at] = Some(vote);
        vote
    }

    /// 单格投票。空气也参与投票：可见方块的总数多于空气（平票算可见）才是实心，
    /// 实心时取出现最多的可见方块，同数取露在上面的，再同取编号小的。这样地表最多抬高半个粗格，不会凭空长出沙脊。
    fn vote(&mut self, cell: [Coord; 3]) -> Vote {
        let s = self.step;
        let all = (s * s * s) as u32;
        let [x, y, z] = cell.map(|c| c * coord(s));
        let low = BlockPos::new(x, y, z);
        // 粗格不会跨区块，整块同一种方块时不用数。
        let slot = self.near.slot(low.chunk());
        let same = slot.and_then(|slot| slot.uniform());
        if let Some(only) = same {
            if !only.is(bit::FAR) {
                return (AIR, 0);
            }
            return (lod_lid::shown(s, self.near, cell, only.seen), all);
        }
        let tally = &mut self.tally;
        tally.clear();
        let from = low.local();
        for k in 0..s * s * s {
            let (dx, dz, dy) = (k % s, k / s % s, k / (s * s));
            let at = match slot {
                Some(slot) => slot.at(LocalPos::new(
                    from.x + dx as u8,
                    from.y + dy as u8,
                    from.z + dz as u8,
                )),
                None => self.near.at(low.offset([dx, dy, dz])),
            };
            if !at.is(bit::FAR) {
                continue;
            }
            match tally.iter_mut().find(|t| t.0 == at.seen) {
                Some(t) => (t.1, t.2) = (t.1 + 1, dy),
                None => tally.push((at.seen, 1, dy)),
            }
        }
        let solid: u32 = tally.iter().map(|t| t.1).sum();
        if all > 2 * solid {
            return (AIR, solid);
        }
        let most = tally
            .iter()
            .max_by_key(|&&(id, n, top)| (n, top, std::cmp::Reverse(id.0)))
            .map_or(AIR, |t| t.0);
        (lod_lid::shown(s, self.near, cell, most), solid)
    }
}
