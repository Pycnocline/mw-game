//! 设备部件的外观换装：成形待机、运转、不成形各用 [`mw_world::glow`] 的哪个变体。
//!
//! 站点不改世界，只回答“哪一格该是哪个方块”，由宿主写进世界；写入产生的方块事件下一刻照常喂回
//! [`PowerPlantSite::apply`](crate::PowerPlantSite::apply)。

use crate::site::PowerPlantSite;
use crate::status::PlantStatus;
use mw_world::{BlockAccess, BlockId, BlockPos, World};
use std::collections::BTreeSet;

impl PowerPlantSite {
    /// 部件该换的外观：成形的设备把控制器与线圈换成待机外观，运转中换成运转外观，
    /// 不成形的设备（拆了、缺格）换回本名。返回要写进世界的（位置，方块编号），由宿主落到世界里；
    /// 站点不改世界，写入产生的方块事件下一刻照常喂回 [`Self::apply`]。`now_ms` 是工厂的游戏毫秒。
    pub fn take_appearance_edits(
        &mut self,
        world: &World,
        now_ms: u64,
    ) -> Vec<(BlockPos, BlockId)> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        let mut covered = BTreeSet::new();
        let mut out = Vec::new();
        for plant in rows.values() {
            let lit = now_ms < plant.lit_until;
            for &cell in &plant.cells {
                covered.insert(cell);
                let Some(block) = world.block(cell) else {
                    continue;
                };
                let Some(g) = self.glows.get(&block) else {
                    continue;
                };
                let want = if lit { g.lit } else { g.ready };
                if block != want {
                    out.push((cell, want));
                }
            }
        }
        for &pos in &self.dressed {
            if covered.contains(&pos) {
                continue;
            }
            let Some(block) = world.block(pos) else {
                continue;
            };
            if let Some(g) = self.glows.get(&block).filter(|g| g.base != block) {
                out.push((pos, g.base));
            }
        }
        out.extend(self.screens.edits(now_ms, world, &rows, |p| {
            p.status(&self.plants.ids) == PlantStatus::Running
        }));
        out
    }
}
