//! 载具上的机器、电力设备和储罐。
//!
//! 内容仍归工厂，只是搬到口袋坐标（`mw_fleet::pocket`）停放。能在车上运转的由 `running.rs` 把方块
//! 报给工厂后认领，其余一直停放着：不推进，照常存档，停车后接着用。搬动的清单和方块变化写在同一条日志里，重放时照着再搬一遍。
use super::cargo::{elders, Spilt};
use super::Decks;
use crate::authority::block_table::packs;
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::PhysicsBlocks;
use anyhow::{Context, Result};
use mw_factory_host::Haul;
use mw_fleet::{orphans, pocket, pocketed, Moved, Outcome, Place, SpaceKey};
use mw_runtime::action::ResKey;
use mw_save::{Reader, Writer};
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};
use std::collections::BTreeSet;
use std::sync::Arc;

/// 对停放内容的一次改动。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) enum Work {
    Haul(Haul),
    /// 方块没了，内容倒出来。
    Discard(BlockPos),
}

impl Work {
    pub(super) fn write(&self, w: &mut Writer) {
        match self {
            Self::Haul(h) => {
                w.u8(h.turn % 4).pos(h.from).pos(h.to);
            }
            Self::Discard(at) => {
                w.u8(4).pos(*at);
            }
        }
    }

    pub(super) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(match r.u8()? {
            turn @ 0..4 => Self::Haul(Haul {
                from: r.pos()?,
                to: r.pos()?,
                turn,
            }),
            4 => Self::Discard(r.pos()?),
            _ => return Err("设备搬动的种类不认识".into()),
        })
    }
}

impl Decks {
    /// 等着和方块变化一起进日志的搬动。
    pub(super) fn take_works(&mut self) -> Vec<Work> {
        std::mem::take(&mut self.works)
    }
}

impl AuthorityState {
    /// 载具和大环上的方块定义：在物理用的那份之外，还认得玩法包的方块。
    pub(in crate::authority) fn deck_blocks(&mut self) -> Result<Arc<PhysicsBlocks>> {
        if let Some(blocks) = &self.decks.blocks {
            return Ok(blocks.clone());
        }
        let built = PhysicsBlocks::build_with(&self.block_names, Some(packs()?))?;
        Ok(self.decks.blocks.insert(Arc::new(built)).clone())
    }

    /// 车上全部设备的口袋，运转的和停工的都算。
    fn stowed_aboard(&self) -> Vec<BlockPos> {
        let factory = self.factory.as_ref().map(|f| f.state().stowed());
        let all = factory.into_iter().flatten();
        let parked = all.filter(|at| pocketed(*at).is_some());
        let both: BTreeSet<_> = parked.chain(self.decks.running.pockets()).collect();
        both.into_iter().collect()
    }

    /// 改停放的内容并记下来，由紧接着的 `commit_decks` 写进日志。
    fn carry_works(&mut self, works: Vec<Work>) -> Result<Vec<(BlockPos, ResKey, u32)>> {
        if works.is_empty() {
            return Ok(Vec::new());
        }
        let out = self.carry(&works)?;
        self.decks.works.extend(works);
        Ok(out)
    }

    /// 照清单改工厂里的内容，返回倒出来的东西：在哪一格、哪种物品、几个。
    fn carry(&mut self, works: &[Work]) -> Result<Vec<(BlockPos, ResKey, u32)>> {
        let host = self.factory.as_mut().context("factory missing")?;
        let mut out = Vec::new();
        // 接连的搬动是同一次搬家，要一起交：整条管线都在里面，管里的货才跟得上。
        let mut hauls = Vec::new();
        for (i, work) in works.iter().enumerate() {
            match *work {
                Work::Haul(h) => {
                    hauls.push(h);
                    if !matches!(works.get(i + 1), Some(Work::Haul(_))) {
                        host.state_mut().haul(&std::mem::take(&mut hauls));
                    }
                }
                Work::Discard(at) => {
                    let block = self.decks.running.forget(at);
                    let boxes = &mut self.chests.containers;
                    let (items, touched) = host.discard_aboard(at, block, boxes);
                    if touched {
                        self.chests.mark_external();
                    }
                    let table = host.state().industry.items();
                    let known = items
                        .into_iter()
                        .filter(|(id, _)| (*id as usize) < table.len());
                    out.extend(known.map(|(id, n)| {
                        let key = table.get(mw_items::ItemId(id)).key.clone();
                        (at, ResKey::plain(key), n)
                    }));
                }
            }
        }
        Ok(out)
    }

    /// 重放一条日志里的搬动。那一条的方块变化要在这之后才生效，与当时的次序一致。
    pub(super) fn redo_works(&mut self, works: &[Work]) -> Result<()> {
        if works.is_empty() {
            return Ok(());
        }
        self.sync_factory_ground()?;
        self.carry(works)?;
        Ok(())
    }

    /// 方块搬了家，机器、电力设备和储罐的内容跟着搬。`turn` 是转过几个直角。
    pub(super) fn haul_works(&mut self, moved: &[Moved], turn: u8) -> Result<()> {
        if self.factory.is_none() || moved.is_empty() {
            return Ok(());
        }
        // 工厂先看过此前的方块变化，停放的内容才不会被当成过期的丢掉。
        self.sync_factory_ground()?;
        let spot = |p: Place| match p {
            Place::World(p) => p,
            Place::Space(key, p) => pocket(key, p),
        };
        let factory = self.factory.as_ref().context("factory missing")?.state();
        let lines = factory.haul_spots();
        let all = moved.iter().map(|m| (spot(m.from), spot(m.to)));
        let works = all
            .filter(|(from, _)| factory.holds(*from) || lines.contains(from))
            .map(|(from, to)| Work::Haul(Haul { from, to, turn }))
            .collect();
        self.carry_works(works)?;
        Ok(())
    }

    /// 撞碎、撞断以后：内容跟着方块去新的那一辆，方块没了的掉在碎掉的地方。
    pub(in crate::authority) fn works_after(&mut self, out: &Outcome) -> Result<Vec<Spilt>> {
        if out.lost.is_empty() && out.split.is_empty() {
            return Ok(Vec::new());
        }
        self.tidy_bodies(out)?;
        let (mut works, mut hauls) = (Vec::new(), Vec::new());
        let mut spots = Vec::new();
        let own: BTreeSet<_> = self.stowed_aboard().into_iter().collect();
        let mut all = self
            .factory
            .as_ref()
            .map(|f| f.state().haul_spots())
            .unwrap_or_default();
        all.extend(&own);
        for at in all {
            let Some((key, cell)) = pocketed(at) else {
                continue;
            };
            let from = |k| elders(&out.split, k).any(|e| e == key);
            let mut lost = out.lost.iter();
            if let Some(l) = lost.find(|l| l.from.1 == cell && from(l.from.0)) {
                // 管线两端的箱子归容器域，它们的内容在 `cargo.rs` 里掉出来。
                if own.contains(&at) {
                    spots.push((at, l.at));
                    works.push(Work::Discard(at));
                }
                continue;
            }
            let heir = out.split.iter().map(|(_, new)| *new).find(|new| {
                let there = pocket(*new, cell);
                *new != key
                    && from(*new)
                    && self
                        .decks
                        .pocket_cell([there.x, there.y, there.z])
                        .is_some()
            });
            hauls.extend(heir.map(|new| {
                Work::Haul(Haul {
                    from: at,
                    to: pocket(new, cell),
                    turn: 0,
                })
            }));
        }
        works.extend(hauls);
        let held = self.carry_works(works)?.into_iter();
        Ok(held
            .filter_map(|(at, key, count)| {
                let at = spots.iter().find(|(p, _)| *p == at)?.1;
                Some(Spilt { at, key, count })
            })
            .collect())
    }

    /// 车上的这几格刚被挖掉：里面的东西掉在 `feet`。
    pub(in crate::authority) fn works_dug(
        &mut self,
        key: SpaceKey,
        cells: impl Iterator<Item = BlockPos>,
        feet: [f32; 3],
    ) -> Result<Vec<Spilt>> {
        let Some(factory) = self.factory.as_ref() else {
            return Ok(Vec::new());
        };
        let live: BTreeSet<_> = self.decks.running.pockets().collect();
        let pockets = cells.map(|c| pocket(key, c));
        let held = pockets.filter(|at| factory.state().holds(*at) || live.contains(at));
        let works = held.map(Work::Discard).collect();
        let out = self.carry_works(works)?.into_iter();
        Ok(out
            .map(|(_, key, count)| Spilt {
                at: feet,
                key,
                count,
            })
            .collect())
    }

    /// 撞坏了主格的整机不留看不见的占位格。
    fn tidy_bodies(&mut self, out: &Outcome) -> Result<()> {
        let blocks = self.deck_blocks()?;
        let broken = out.lost.iter().any(|l| blocks.body(l.block).is_some());
        if out.split.is_empty() && !broken {
            return Ok(());
        }
        let lost = out.lost.iter().map(|l| l.from.0);
        let split = out.split.iter().flat_map(|(old, new)| [*old, *new]);
        let keys: BTreeSet<SpaceKey> = lost.chain(split).collect();
        let (yard, spaces) = self.decks.parts().context("fleet missing")?;
        for key in keys {
            let left = spaces
                .get(key)
                .map_or_else(Vec::new, |s| orphans(s, &*blocks));
            for at in left {
                if let Some(space) = spaces.get_mut(key) {
                    space.set(at, AIR);
                }
                yard.fleet.edited(spaces, &yard.catalog, key, at);
            }
        }
        Ok(())
    }

    /// 出发时哪些设备先停工，说一句；保不住流体、存电或设置的点名说清。
    pub(in crate::authority) fn idle_note(
        &self,
        idle: &BTreeSet<BlockId>,
        blocks: &dyn BlockRegistry,
    ) -> Option<String> {
        if idle.is_empty() {
            return None;
        }
        let factory = self.factory.as_ref().map(|f| f.state());
        let items = self.players.registry();
        let names: BTreeSet<&str> = idle
            .iter()
            .filter(|b| factory.is_some_and(|f| f.loses(blocks, **b)))
            .filter_map(|b| self.block_names.get(b.0 as usize))
            .filter_map(|n| mw_sandbox::mapping::drop_for_block(items, n))
            .filter_map(|key| items.id(&key))
            .map(|id| items.get(id).name.as_str())
            .collect();
        let mut note =
            "有些设备在车上先停工，停车后接着用；机器和储罐里的东西都替你留着。".to_owned();
        if !names.is_empty() {
            let names = names.into_iter().collect::<Vec<_>>().join("、");
            note += &format!("{names} 里的物品掉在出发的地方，流体、存电和设置保不住。");
        }
        Some(note)
    }
}
