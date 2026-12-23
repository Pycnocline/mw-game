//! 载具和大环上的箱子和熔炉。内容仍归容器域，只是记在口袋坐标（`mw_fleet::pocket`）。
//!
//! 方块搬家时内容跟着搬，和方块的变化写在同一条日志里；撞碎的掉出来，断开的跟着断下来的那辆走。
use super::journal::Cause;
use super::yard::landed;
use super::Decks;
use crate::authority::death_scatter::{table_index, DROP_CAP, PILE};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::ChunkEdits;
use crate::authority::writers;
use anyhow::Result;
use mw_fleet::{pocket, pocketed, Moved, Outcome, Place, SpaceKey, PINNED};
use mw_mod_containers::{lock_slots, ContainersStage, Write};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_mod_terrain::BreakSpec;
use mw_runtime::action::ResKey;
use mw_space_store::Space;
use mw_world::{BlockPos, World, AIR};

/// 撞碎的箱子里掉出来的一种东西。
pub(in crate::authority) struct Spilt {
    pub(super) at: [f32; 3],
    pub(super) key: ResKey,
    pub(super) count: u32,
}

/// 这种方块能不能带着里面的东西上车。工作台没有内容，也算。
pub(in crate::authority) fn carries(spec: &BreakSpec) -> bool {
    let holds = spec.container.is_some() || lock_slots(&spec.name).is_some_and(|n| n > 0);
    (holds && !PINNED.contains(&spec.name.as_str())) || spec.name == "base:workbench"
}

fn raw(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

/// 新断出来的 `key` 原来是哪辆，一直找到最初那辆，含它自己。
pub(super) fn elders(
    split: &[(SpaceKey, SpaceKey)],
    key: SpaceKey,
) -> impl Iterator<Item = SpaceKey> + '_ {
    std::iter::successors(Some(key), |k| {
        split.iter().find(|(_, new)| new == k).map(|(old, _)| *old)
    })
}

impl Decks {
    /// 载具上的口袋坐标此刻在主世界哪里。
    pub(in crate::authority) fn pocket_point(&self, at: [i32; 3]) -> Option<[f64; 3]> {
        let (key, cell) = pocketed(BlockPos::new(at[0], at[1], at[2]))?;
        let pose = self.yard.as_ref()?.fleet.pose(key)?;
        Some(pose.point_out(raw(cell).map(|v| f64::from(v) + 0.5)))
    }

    /// 主世界的一点换成载具 `key` 的坐标。
    pub(in crate::authority) fn point_in(&self, key: SpaceKey, at: [f64; 3]) -> Option<[f64; 3]> {
        Some(self.yard.as_ref()?.fleet.pose(key)?.point_in(at))
    }

    /// 口袋所在的空间和格子，那里得有方块。
    pub(in crate::authority) fn pocket_cell(&self, at: [i32; 3]) -> Option<(SpaceKey, BlockPos)> {
        let (key, cell) = pocketed(BlockPos::new(at[0], at[1], at[2]))?;
        // 刚断出来的那辆还没有修订，所以直接看空间。
        let space = self.spaces.get(key)?;
        (space.get(cell) != AIR).then_some((key, cell))
    }

    /// 口袋所在的那辆载具或那座环的方块。
    pub(in crate::authority) fn pocket_space(&self, at: [i32; 3]) -> Option<&Space> {
        self.spaces.get(self.pocket_cell(at)?.0)
    }
}

impl AuthorityState {
    /// 搬运清单里装着东西的方块，内容也要搬。
    pub(in crate::authority) fn cargo_moves(&self, moved: &[Moved]) -> ContainersStage {
        let spot = |p: Place| match p {
            Place::World(p) => raw(p),
            Place::Space(key, p) => raw(pocket(key, p)),
        };
        let all = moved.iter().map(|m| (spot(m.from), spot(m.to)));
        let mut stage = ContainersStage::default();
        stage.relocate(all.filter(|(from, _)| self.chests.containers.get(*from).is_some()));
        stage
    }

    /// 撞碎、撞断以后：内容跟着方块去新的那一辆，方块没了的掉出来。
    ///
    /// 带附加数据的东西存不进掉落物，地上的掉落物满了时其余的也放不下，都留在口袋里，由 `return_strays` 还给附近的人。
    pub(in crate::authority) fn cargo_after(
        &mut self,
        out: &Outcome,
    ) -> (ContainersStage, Vec<Spilt>) {
        let (mut stage, mut spilt) = (ContainersStage::default(), Vec::new());
        let boxes = &self.chests.containers;
        if boxes.is_empty() || (out.lost.is_empty() && out.split.is_empty()) {
            return (stage, spilt);
        }
        let mut kept = Vec::new();
        let drops = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID);
        let mut room = drops.map_or(0, |(_, s)| DROP_CAP.saturating_sub(s.drop_count));
        for lost in &out.lost {
            let (key, cell) = lost.from;
            for k in elders(&out.split, key) {
                let at = raw(pocket(k, cell));
                let Some(chest) = boxes.get(at) else {
                    continue;
                };
                let mut slots = chest.keyed();
                for slot in &mut slots {
                    let falls = |(key, n): &mut (ResKey, u32)| {
                        let piles = n.div_ceil(PILE) as usize;
                        let fits = piles <= room && table_index(self, key).is_some();
                        room -= if fits { piles } else { 0 };
                        fits
                    };
                    if let Some((key, count)) = slot.take_if(falls) {
                        let at = lost.at;
                        spilt.push(Spilt { at, key, count });
                    }
                }
                let write = if slots.iter().all(Option::is_none) {
                    Write::Remove
                } else {
                    kept.push((at, lost.at));
                    Write::Image(slots)
                };
                stage.put(at, write);
            }
        }
        for (at, _) in boxes.iter() {
            let Some((key, cell)) = pocketed(BlockPos::new(at[0], at[1], at[2])) else {
                continue;
            };
            if stage.write(*at).is_some() {
                continue;
            }
            let heir = out.split.iter().map(|(_, new)| *new).find(|new| {
                *new != key
                    && elders(&out.split, *new).any(|k| k == key)
                    && self.decks.pocket_cell(raw(pocket(*new, cell))).is_some()
            });
            stage.relocate(heir.map(|new| (*at, raw(pocket(new, cell)))));
        }
        for (at, spot) in kept {
            self.decks.strays.note(at, spot);
        }
        (stage, spilt)
    }

    /// 箱子里撒出来的东西落在地上。
    pub(in crate::authority) fn spill_cargo(&mut self, spilt: Vec<Spilt>) -> Result<()> {
        for s in spilt {
            if let Some(item) = table_index(self, &s.key) {
                let at = s.at.map(|v| v.floor() as i32);
                self.land_spoil_as(writers::FLEET, at, (item, s.count))?;
            }
        }
        Ok(())
    }

    /// 坐在车上挖掉机器：里面的东西落在空间里的 `at`，不掉到车外。空间没了就照旧落在外面。
    pub(in crate::authority) fn spill_aboard(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        spilt: Vec<Spilt>,
    ) -> Result<()> {
        if self.decks.craft(key).is_none() && self.decks.ring(key).is_none() {
            return self.spill_cargo(spilt);
        }
        for s in spilt {
            let Some(item) = table_index(self, &s.key) else {
                continue;
            };
            let mut left = s.count;
            while left > 0 {
                let n = left.min(PILE);
                left -= n;
                self.land_scatter_in(writers::FLEET, (key.0, raw(at)), (item, n))?;
            }
        }
        Ok(())
    }

    /// 命令引起的变化，见 [`Self::commit_decks`]。
    pub(in crate::authority) fn commit_landed(
        &mut self,
        cause: Option<Cause<'_>>,
        world: &World,
        moved: &[Moved],
        turn: u8,
    ) -> Result<()> {
        self.commit_landed_with_drops(cause, world, moved, turn, None)
    }

    /// 同 [`Self::commit_landed`]，并在同一条交接日志里附带掉落物迁出命令。
    pub(in crate::authority) fn commit_landed_with_drops(
        &mut self,
        cause: Option<Cause<'_>>,
        world: &World,
        moved: &[Moved],
        turn: u8,
        drops_payload: Option<Vec<u8>>,
    ) -> Result<()> {
        self.haul_works(moved, turn)?;
        let boxes = self.cargo_moves(moved);
        let mut parts: Vec<_> = self.chest_part(&boxes).into_iter().collect();
        let drops_meta = drops_payload.as_deref().map(|payload| {
            let (writer, op_opt) = match cause {
                Some(((player, op, _), _)) => (player.0, Some(op.0)),
                None => (writers::FLEET, None),
            };
            let (w, op, rev, part) = self.drops_evacuate_part(writer, op_opt, payload);
            parts.push(part);
            (w, op, rev)
        });
        self.commit_decks(cause, &landed(world, moved), parts)?;
        self.chests.commit(boxes, self.world.now_ms());
        if let (Some(meta), Some(payload)) = (drops_meta, drops_payload) {
            self.submit_drops_part(meta, payload)?;
        }
        Ok(())
    }

    /// 撞碎或断开以后：载具和箱子的变化记进日志，掉下来的东西落在地上。
    /// 可选地在同一条交接日志里附带消失空间的掉落物迁出命令。
    pub(super) fn settle_with_drops(
        &mut self,
        cause: Option<Cause<'_>>,
        edits: &ChunkEdits,
        out: &Outcome,
        drops_payload: Option<Vec<u8>>,
    ) -> Result<()> {
        let held = self.works_after(out)?;
        let (boxes, mut spilt) = self.cargo_after(out);
        spilt.extend(held);
        let mut parts: Vec<_> = self.chest_part(&boxes).into_iter().collect();
        let drops_meta = drops_payload.as_deref().map(|payload| {
            let (writer, op_opt) = match cause {
                Some(((player, op, _), _)) => (player.0, Some(op.0)),
                None => (writers::FLEET, None),
            };
            let (w, op, rev, part) = self.drops_evacuate_part(writer, op_opt, payload);
            parts.push(part);
            (w, op, rev)
        });
        self.commit_decks(cause, edits, parts)?;
        self.chests.commit(boxes, self.world.now_ms());
        if let (Some(meta), Some(payload)) = (drops_meta, drops_payload) {
            self.submit_drops_part(meta, payload)?;
        }
        self.spill(&out.lost)?;
        self.spill_cargo(spilt)
    }
}
