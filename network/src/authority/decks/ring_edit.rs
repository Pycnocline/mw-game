//! 大环上的挖放：能改哪些格子、改动怎样进日志，以及客户端缺哪些。
//!
//! 环第一次被改时才进日志，记它的摆放，不记铺面：重放时照同一套规则重新铺。没改过的环丢了也不要紧，
//! 开服后会再放一座一样的。
use super::journal::Delta;
use super::Decks;
use anyhow::{anyhow, ensure, Context, Result};
use mw_forge_ring::{decode_owner, furnish, wrap};
use mw_motion::Time;
use mw_ring::{Cell, PlaceCheck, RingShape};
use mw_space::Grid;
use mw_space_store::{Space, SpaceKey, Wrap};
use mw_space_walk::{decode_ring, ring_shape_of, Ring};
use mw_world::{can_stand, BlockId, BlockPos, BlockRegistry, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 缺的格子比这多就整份重发。
const MOST_CELLS: usize = 2048;

/// 一座环开服以来的改动。
pub(super) struct Log {
    revision: u64,
    /// 改过的格子，和最近一次改动时的修订。
    cells: BTreeMap<BlockPos, u64>,
}

impl Default for Log {
    fn default() -> Self {
        Self {
            revision: 1,
            cells: BTreeMap::new(),
        }
    }
}

/// 客户端手里那份和现在差在哪。
pub(in crate::authority) enum Patch {
    /// 整份，`mw_space_store::Space::pack` 的结果。
    Whole(Arc<Vec<u8>>),
    /// 只有这些格子变了。
    Cells(Vec<(BlockPos, BlockId)>),
}

impl Decks {
    /// 大环的转动；载具和不存在的编号为 `None`。
    pub(in crate::authority) fn ring(&self, key: SpaceKey) -> Option<(&Ring, &Space)> {
        Some((self.rings.get(&key)?, self.spaces.get(key)?))
    }

    /// 环上的一点在 `now_ms` 时位于主世界哪一格。
    pub(in crate::authority) fn ring_point(
        &self,
        key: SpaceKey,
        at: [f64; 3],
        now_ms: u64,
    ) -> Option<[i32; 3]> {
        let now = Time::from_ms(i64::try_from(now_ms).ok()?);
        let shape = ring_shape_of(self.spaces.get(key)?);
        let placed = self.rings.get(&key)?.placed_for(shape, now)?;
        Some(placed.point_out(at).map(|v| v.floor() as i32))
    }

    /// 一座环现在的修订。
    pub(in crate::authority) fn ring_revision(&self, key: SpaceKey) -> u64 {
        self.ring_logs.get(&key).map_or(1, |log| log.revision)
    }

    /// 手里是 `since` 那一版的客户端缺什么，和现在的修订。0 表示手里没有。
    pub(in crate::authority) fn ring_patch(
        &mut self,
        key: u32,
        since: u64,
        names: &[String],
    ) -> Result<(u64, Patch)> {
        let at = SpaceKey(key);
        let revision = self.ring_revision(at);
        let space = self.ring(at).context("no such ring")?.1;
        if (1..=revision).contains(&since) {
            let log = self.ring_logs.get(&at);
            let cells = log.into_iter().flat_map(|log| &log.cells);
            let late: Vec<_> = cells
                .filter(|(_, rev)| **rev > since)
                .map(|(&p, _)| (p, space.get(p)))
                .take(MOST_CELLS + 1)
                .collect();
            if late.len() <= MOST_CELLS {
                return Ok((revision, Patch::Cells(late)));
            }
        }
        Ok((revision, Patch::Whole(self.packed(key, names)?)))
    }

    /// 改环上的一格，没了支撑的花草跟着消失。
    pub(in crate::authority) fn set_on_ring(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        block: BlockId,
        blocks: &dyn BlockRegistry,
    ) -> Result<()> {
        ensure!(self.rings.contains_key(&key), "没有这座环");
        let space = self.spaces.get_mut(key).context("没有这座环")?;
        space.set(at, block).context("超出环的范围")?;
        self.orphans.touched(key);
        let above = at.offset([0, 1, 0]);
        let top = space.get(above);
        if top != AIR && !can_stand(&*space, blocks, above, top) {
            space.set(above, AIR);
        }
        Ok(())
    }

    /// 上次以来各座环的变化。没记过的环先记它自己。
    pub(super) fn ring_deltas(&mut self) -> Vec<Delta> {
        let mut out = Vec::new();
        for &key in self.rings.keys() {
            let Some(space) = self.spaces.get_mut(key) else {
                continue;
            };
            let changes = space.take_changes();
            if changes.is_empty() {
                continue;
            }
            if self.logged.insert(key) {
                out.push(Delta::Ring(key, space.note().to_vec()));
            }
            let spots = changes.iter().map(|change| change.pos);
            self.running.touch_cells(key, spots);
            let log = self.ring_logs.entry(key).or_default();
            log.revision += 1;
            let revision = log.revision;
            log.cells
                .extend(changes.iter().map(|change| (change.pos, revision)));
            let cells = changes.into_iter().map(|c| (c.pos, c.new)).collect();
            out.push(Delta::Set(key, cells));
            self.packed.remove(&key);
        }
        out
    }

    /// 忘掉一座环。
    pub(super) fn forget_ring(&mut self, key: SpaceKey) {
        self.spaces.remove(key);
        self.running.touch(key);
        self.rings.remove(&key);
        self.owners.remove(&key);
        self.packed.remove(&key);
        self.ring_logs.remove(&key);
        self.logged.remove(&key);
    }

    /// 重放一座环的出现。存档里已经有它时保留存下的方块。
    pub(super) fn replay_ring(
        &mut self,
        key: SpaceKey,
        note: Vec<u8>,
        blocks: &dyn BlockRegistry,
    ) -> Result<()> {
        let (ring, _) = decode_ring(&note).context("bad ring in the log")?;
        let owner = decode_owner(&note);
        // 同一座熔星炉拆了重搭：旧的环不在日志里收走，新的出现就说明旧的没了。
        let old: Vec<SpaceKey> = (self.owners.iter())
            .filter(|(k, o)| **k != key && owner.is_some_and(|new| new.controller == o.controller))
            .map(|(k, _)| *k)
            .collect();
        old.into_iter().for_each(|k| self.forget_ring(k));
        if !self.rings.contains_key(&key) {
            let size = if owner.is_some() {
                wrap()
            } else {
                let s = RingShape::standard();
                Wrap::new(s.along(), s.around())
            };
            let mut space = Space::looped(size.context("bad ring size")?);
            if owner.is_some() {
                furnish(&mut space, blocks).map_err(|e| anyhow!(e))?;
            }
            space.set_note(note);
            space.take_changes();
            self.spaces.put(key, space);
        }
        self.rings.insert(key, ring);
        self.owners.extend(owner.map(|o| (key, o)));
        self.logged.insert(key);
        Ok(())
    }
}

/// 这一格能不能挖放（按本环实际尺寸判断）：圆弧边缘和表皮底下的骨架不行。
pub(in crate::authority) fn editable_in(space: &Space, at: BlockPos) -> bool {
    ring_shape_of(space).buildable(Cell {
        u: at.x,
        h: at.y,
        s: at.z,
    })
}

/// 这一格能不能挖放（标准尺寸）：圆弧边缘和表皮底下的骨架不行。
#[cfg(test)]
pub(in crate::authority) fn editable(at: BlockPos) -> bool {
    RingShape::standard().buildable(Cell {
        u: at.x,
        h: at.y,
        s: at.z,
    })
}

/// 校验能否在大环指定格放置新方块（按本环实际尺寸判断内甲板限高）。
pub(in crate::authority) fn check_place(space: &Space, at: BlockPos) -> PlaceCheck {
    ring_shape_of(space).check_place(Cell {
        u: at.x,
        h: at.y,
        s: at.z,
    })
}

/// 拒绝超出内甲板限高的放置，并在报错中给出本环上限。
pub(in crate::authority) fn ensure_placeable(space: &Space, at: BlockPos) -> Result<()> {
    if let PlaceCheck::OverHeight { max_height } = check_place(space, at) {
        anyhow::bail!("超出内甲板建筑限高（上限 {max_height} 层）");
    }
    Ok(())
}

/// 绕圈的格子有许多种写法，换成离 `feet` 最近的那种（按本环实际尺寸）。
pub(in crate::authority) fn near_in(space: &Space, pos: [i32; 3], feet: [f32; 3]) -> [i32; 3] {
    let mid = pos.map(|v| f64::from(v) + 0.5);
    let grid = Grid::Ring(ring_shape_of(space));
    grid.near(mid, feet.map(f64::from))
        .map(|v| v.floor() as i32)
}
