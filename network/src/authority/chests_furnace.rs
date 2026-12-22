//! 服务端熔炉的燃烧补算：不逐刻推进，只在读写某座熔炉时按游戏时间补算到“现在”。
//!
//! 补算与步长无关（见 `mw_mod_containers::step_furnace`），所以在命令执行时补算、
//! 崩溃重放时按记录里的时间补算、存档前统一补算，得到同一个结果。每座熔炉记着自己已算到的时间；
//! 装载时一律从装载那一刻起算（存档前已统一补算过）。补算不改容器修订：命令按内容核对，
//! 读取方拿到的是补算后的内容。

use super::chests::ChestHost;
use super::chests_view::ChestSnap;
use mw_items::RecipeRegistry;
use mw_mod_containers::{ContainersStage, Write};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 熔炉的存档域名，与客户端存档一致（`furnaces` v2）。
pub(super) const FURNACES_STATE: &str = "furnaces";

/// 熔炉补算的状态。没有配方表（测试里的空宿主）就不补算。
#[derive(Default)]
pub(super) struct FurnaceSim {
    recipes: Option<Arc<RecipeRegistry>>,
    /// 各炉已算到的游戏时间；没登记的炉子按 `epoch` 起算。
    clock: BTreeMap<[i32; 3], u64>,
    epoch: u64,
    /// 漏斗已经跑到的周期号；装载后第一刻只记下，不补跑停服期间。
    pub(super) hopper_slot: Option<u64>,
    /// 补算改过熔炉内容，下次存档要写。
    pub(super) dirty: bool,
}

impl FurnaceSim {
    /// 装上的配方表。
    pub(super) fn recipes(&self) -> Option<&RecipeRegistry> {
        self.recipes.as_deref()
    }
}

impl ChestHost {
    /// 装上配方表，并把已有熔炉的起算时间定在 `now_ms`。
    pub(super) fn with_sim(mut self, recipes: Arc<RecipeRegistry>, now_ms: u64) -> Self {
        self.containers
            .set_pairs(mw_mod_containers::pairs(&recipes));
        self.sim.recipes = Some(recipes);
        self.sim.epoch = now_ms;
        self
    }

    fn behind(&self, pos: [i32; 3], now_ms: u64) -> u64 {
        let from = self.sim.clock.get(&pos).copied().unwrap_or(self.sim.epoch);
        now_ms.saturating_sub(from)
    }

    /// 把 `pos` 处的熔炉补算到 `now_ms`。
    pub(super) fn catch_up(&mut self, pos: [i32; 3], now_ms: u64) {
        let Some(recipes) = self.sim.recipes.clone() else {
            return;
        };
        if !self.containers.get(pos).is_some_and(|c| c.is_furnace()) {
            return;
        }
        let dt = self.behind(pos, now_ms);
        if self.containers.advance_furnace(pos, &recipes, dt) {
            self.sim.dirty = true;
        }
        let at = self.sim.clock.entry(pos).or_insert(self.sim.epoch);
        *at = (*at).max(now_ms);
    }

    /// 提交前：差量碰到的熔炉先补算到 `now_ms`，燃烧状态才与命令核对时看到的一致。
    pub(super) fn catch_up_written(&mut self, stage: &ContainersStage, now_ms: u64) {
        let moved = stage.moves().iter().map(|(from, _)| from);
        for pos in stage.writes().map(|(p, _)| p).chain(moved) {
            self.catch_up(*pos, now_ms);
        }
    }

    /// 存档前：全部熔炉补算到 `now_ms`。
    pub(super) fn catch_up_all(&mut self, now_ms: u64) {
        let all: Vec<_> = self
            .containers
            .iter()
            .filter(|(_, c)| c.is_furnace())
            .map(|(p, _)| *p)
            .collect();
        for pos in all {
            self.catch_up(pos, now_ms);
        }
    }

    /// 提交后：新建的熔炉从 `now_ms` 起算，移除的忘掉。
    pub(super) fn after_commit(&mut self, written: &[([i32; 3], Write)], now_ms: u64) {
        for (pos, write) in written {
            match write {
                Write::Furnace(_) => {
                    self.sim.clock.insert(*pos, now_ms);
                }
                Write::Remove => {
                    self.sim.clock.remove(pos);
                }
                Write::Image(_) | Write::Drawer(..) | Write::Disposal(_) => {}
            }
        }
    }

    /// 搬了家的熔炉接着原来的时间算。
    pub(super) fn after_moves(&mut self, moves: &[mw_mod_containers::Move]) {
        let clock = &mut self.sim.clock;
        let lifted: Vec<_> = moves
            .iter()
            .filter_map(|(from, to)| Some((*to, clock.remove(from)?)))
            .collect();
        clock.extend(lifted);
    }

    /// `real` 处容器的副本，当成在 `shown`；熔炉已补算到 `now_ms`。
    pub(super) fn snap_as(&self, real: [i32; 3], shown: [i32; 3], now_ms: u64) -> ChestSnap {
        let mut snap = ChestSnap::copy_as(&self.containers, &[(real, shown)]);
        if let Some(recipes) = &self.sim.recipes {
            snap.advance(shown, recipes, self.behind(real, now_ms));
        }
        snap
    }

    /// 只含 `cells` 处容器的副本，其中的熔炉已补算到 `now_ms`。
    pub(super) fn snap_at(&self, cells: &[[i32; 3]], now_ms: u64) -> ChestSnap {
        let mut snap = self.snap(cells);
        if let Some(recipes) = &self.sim.recipes {
            for &pos in cells {
                snap.advance(pos, recipes, self.behind(pos, now_ms));
            }
        }
        snap
    }
}
