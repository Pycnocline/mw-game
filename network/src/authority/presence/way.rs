//! 身体上的一点沿主世界的直线走过去，途中有没有碰到主世界或附着空间的方块。
//!
//! 附着空间是弯的、又在转，不能像主世界那样拿盒子整段扫过去，这里沿路密集取样。
use super::motion::TerrainView;
use super::AuthorityState;
use crate::authority::block_table::WalkBoxes;
use crate::authority::decks::{Deck, DeckCell};
use crate::authority::{TerrainSnapshot, TERRAIN_ID};
use mw_world::{Aabb, BlockAccess, BlockId, BlockPos};

/// 位置（主世界坐标）。
pub(super) type Point = [f64; 3];

/// 取样间隔，格。比最薄的板还密。
const SAMPLE: f64 = 0.08;
/// 结构转过来盖住了人时，还允许在方块里走多深，格。
const BURIED: f64 = 1.2;
/// 位移小于这么多算没动，格。
const STILL: f64 = 0.01;

/// 一次核对看到的周围：主世界和此刻的全部附着空间。
pub(super) struct Around<'a> {
    pub(super) st: &'a AuthorityState,
    pub(super) ticket: &'a [u8; 32],
    pub(super) decks: Vec<(u32, Deck<'a>)>,
}

impl<'a> Around<'a> {
    pub(super) fn new(st: &'a AuthorityState, ticket: &'a [u8; 32], ms: u64) -> Self {
        Self {
            st,
            ticket,
            decks: st.decks.all(ms).collect(),
        }
    }

    /// 能不能走过去。沿途主世界区块须已载入并得到授权。`own` 是已经另外查过的空间。
    ///
    /// 起点可能被转过来的结构盖住。这时可以往外走出一小段，或者留在离空处一格以内；
    /// 从空处走进方块一律不行，所以挡得住想穿墙的人。
    pub(super) fn passes(&self, from: Point, to: Point, own: Option<u32>) -> bool {
        self.trace(from, to, own).is_some_and(|end| match end {
            End::Open => true,
            End::Buried => distance(from, to) < STILL || self.near_open(to, own),
        })
    }

    /// 与 [`Self::passes`] 相同，但终点必须是空处。上下结构时用，免得借换坐标钻进方块。
    pub(super) fn arrives(&self, from: Point, to: Point) -> bool {
        matches!(self.trace(from, to, None), Some(End::Open))
    }

    fn trace(&self, from: Point, to: Point, own: Option<u32>) -> Option<End> {
        let length = distance(from, to);
        let parts = (length / SAMPLE).ceil().max(1.0) as u32;
        let mut end = End::Buried;
        for k in 0..=parts {
            let t = f64::from(k) / f64::from(parts);
            let p: Point = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t);
            match (self.solid(p, own)?, &end) {
                (true, End::Open) => return None,
                (true, End::Buried) => {}
                (false, End::Buried) if length * t > BURIED => return None,
                (false, _) => end = End::Open,
            }
        }
        Some(end)
    }

    fn near_open(&self, p: Point, own: Option<u32>) -> bool {
        (0..6).any(|k| {
            let mut q = p;
            q[k / 2] += if k % 2 == 0 { 1.0 } else { -1.0 };
            self.solid(q, own) == Some(false)
        })
    }

    /// 这一点是否在方块里，`None` 表示这里不许来。
    fn solid(&self, p: Point, own: Option<u32>) -> Option<bool> {
        let at = cell(p);
        self.st.grants.authorize(self.ticket, at.chunk())?;
        let (_, terrain) = self.st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
        terrain.chunks.get(&at.chunk())?;
        let view = TerrainView(&terrain.chunks);
        let others = self.decks.iter().filter(|(key, _)| Some(*key) != own);
        Some(
            holds(self.st.block_table.walk_boxes(&view, at).as_slice(), p)
                || others.into_iter().any(|(_, deck)| {
                    let inside = deck.placed.point_in(p);
                    holds(boxes(self.st, deck, cell(inside)).as_slice(), inside)
                }),
        )
    }
}

/// 走到头时的情况。
enum End {
    Open,
    /// 整段都在方块里。
    Buried,
}

struct DeckView<'a>(&'a Deck<'a>);

impl BlockAccess for DeckView<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        match self.0.cell(pos) {
            DeckCell::Block(id) => Some(id),
            DeckCell::Frame => None,
        }
    }
}

/// 空间里一格阻挡身体的盒子。
pub(super) fn boxes(st: &AuthorityState, deck: &Deck<'_>, p: BlockPos) -> WalkBoxes {
    match deck.cell(p) {
        DeckCell::Frame => WalkBoxes::Full,
        DeckCell::Block(_) => st.block_table.walk_boxes(&DeckView(deck), p),
    }
}

/// 点是否在所在格的某个盒子里。
fn holds(boxes: &[Aabb], p: Point) -> bool {
    let local = p.map(|v| (v - v.floor()) * 32.0);
    boxes
        .iter()
        .any(|b| (0..3).all(|i| f64::from(b.min[i]) < local[i] && local[i] < f64::from(b.max[i])))
}

fn distance(a: Point, b: Point) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

pub(super) fn cell(p: Point) -> BlockPos {
    let [x, y, z] = p.map(|v| v.floor() as i32);
    BlockPos::new(x, y, z)
}
