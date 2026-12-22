//! 箱子碎了、里面的东西又掉不到地上时，先留在口袋里，附近有人背包空得出来就还给他。
use super::cargo::carries;
use super::Decks;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_mod_containers::{ContainersStage, Write};
use mw_mod_player::Op;
use mw_mod_terrain::BreakSpec;
use mw_session::PlayerId;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 离碎掉的地方多近才算附近。
const NEAR: f32 = 48.0;

/// 口袋里没了主的东西，和它们碎在哪。只在内存里：重开以后不知道碎在哪，就还给任何在线的人。
#[derive(Default)]
pub(super) struct Strays(BTreeMap<[i32; 3], [f32; 3]>);

impl Strays {
    pub fn note(&mut self, pocket: [i32; 3], at: [f32; 3]) {
        self.0.insert(pocket, at);
    }
}

impl Decks {
    /// 口袋对应的那一格上，箱子或熔炉还在不在。
    fn housed(&self, at: [i32; 3], spec: impl Fn(mw_world::BlockId) -> Option<BreakSpec>) -> bool {
        let block = self.pocket_cell(at).and_then(|(key, cell)| {
            let space = self.spaces.get(key)?;
            spec(space.get(cell))
        });
        block.is_some_and(|s| carries(&s))
    }
}

impl AuthorityState {
    /// 每处一次还一堆，装不下就等下一次。背包和口袋的变化记在同一条日志里。
    pub(super) fn return_strays(&mut self) -> Result<()> {
        let boxes = self.chests.containers.iter().map(|(at, _)| *at);
        let lone: Vec<[i32; 3]> = boxes
            .filter(|[x, y, z]| mw_fleet::pocketed(BlockPos::new(*x, *y, *z)).is_some())
            .filter(|at| !self.decks.housed(*at, |b| self.block_table.spec(b)))
            .collect();
        self.decks.strays.0.retain(|at, _| lone.contains(at));
        for at in lone {
            let spot = self.decks.strays.0.get(&at).copied();
            if let Some(player) = self.heir(spot) {
                self.hand_back(at, player)?;
            }
        }
        Ok(())
    }

    /// 最近的活人。
    fn heir(&self, spot: Option<[f32; 3]>) -> Option<PlayerId> {
        let far = |feet: [f32; 3]| {
            let spot = spot.unwrap_or(feet);
            (0..3).map(|i| (feet[i] - spot[i]).powi(2)).sum::<f32>()
        };
        let all = self.online_positions().into_iter();
        all.filter(|(p, _)| self.vitals.rec(p.0).is_none_or(|r| !r.is_dead()))
            .map(|(p, feet)| (p, far(feet)))
            .filter(|(_, d)| *d <= NEAR * NEAR)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(p, _)| p)
    }

    fn hand_back(&mut self, at: [i32; 3], player: PlayerId) -> Result<()> {
        let Some(chest) = self.chests.containers.get(at) else {
            return Ok(());
        };
        let mut slots = chest.keyed();
        let mut bag = None;
        for slot in &mut slots {
            let Some((key, count)) = slot.clone() else {
                continue;
            };
            // 背包装不下的先跳过，后面的也许装得下。
            if let Ok(stage) = self.players.plan(player, Op::Give { key, count }, None) {
                *slot = None;
                bag = Some(stage);
                break;
            }
        }
        let empty = slots.iter().all(Option::is_none);
        if bag.is_none() && !empty {
            return Ok(());
        }
        let mut boxes = ContainersStage::default();
        boxes.put(
            at,
            if empty {
                Write::Remove
            } else {
                Write::Image(slots)
            },
        );
        let part = bag.as_ref().and_then(|b| self.player_part(player, b));
        let parts = part.into_iter().chain(self.chest_part(&boxes)).collect();
        self.commit_decks(None, &Default::default(), parts)?;
        let now_ms = self.world.now_ms();
        if let Some(bag) = bag {
            self.players.commit_stage(bag, now_ms);
        }
        self.chests.commit(boxes, now_ms);
        Ok(())
    }
}
