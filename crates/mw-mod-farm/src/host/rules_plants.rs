//! [`FarmHost`] 的植物统一管理入口：树苗、自然植物、堆肥催熟与确定性收获掉种。

use super::data::cell_arg;
use super::rules::{CropDrops, FarmHost};
use super::sapling::{SaplingState, SAPLING_STAGES};
use super::site::pos_of;
use super::wild_growth::{growth_edit_checked, WildGrowthStep};
use super::wild_plant::{WildPlantKind, WildPlantState};
use mw_crops::plant::{
    pos_subject, roll_chance, CompostResult, PlantBlock, PURPOSE_COMPOST_BOOST,
    PURPOSE_HARVEST_SEED,
};
use mw_crops::PlotState;
use mw_world::BlockPos;

impl FarmHost {
    /// 以指定世界种子记录种在 `pos` 的树苗。
    pub fn plant_sapling_seeded(&mut self, pos: BlockPos, now: u64, seed: i64) {
        self.saplings.plant_seeded(pos, now, seed);
    }

    /// 兼容入口：以种子 0 记下种在 `pos` 的树苗。
    pub fn plant_sapling(&mut self, pos: BlockPos, now: u64) {
        self.saplings.plant(pos, now);
    }

    /// 树苗到期但成树空间受阻时推迟短间隔重试，不重置整棵树计时。
    pub fn defer_sapling(&mut self, pos: BlockPos, now: u64, seed: i64, planted_ms: u64) {
        let state = SaplingState {
            planted_ms,
            stage: SAPLING_STAGES - 1,
            due_ms: now,
            blocked: Some(PlantBlock::Space),
        };
        self.saplings.defer_blocked(pos, now, seed, state);
    }

    /// 移除指定位置的树苗跟踪。
    pub fn remove_sapling(&mut self, pos: BlockPos) -> bool {
        self.saplings.remove(pos)
    }

    /// 查询指定位置的树苗状态。
    pub fn sapling(&self, pos: BlockPos) -> Option<SaplingState> {
        self.saplings.view(pos)
    }

    /// 对指定位置的树苗施用堆肥催熟。
    pub fn feed_sapling(&mut self, pos: BlockPos, now: u64, seed: i64) -> CompostResult {
        self.saplings.compost(pos, now, seed)
    }

    /// 开始跟踪种在 `pos` 的自然植物。
    pub fn plant_wild(&mut self, pos: BlockPos, kind: WildPlantKind, now: u64, seed: i64) {
        self.wild_plants.register(pos, kind, now, seed);
    }

    /// 移除指定位置的自然植物跟踪。
    pub fn remove_wild(&mut self, pos: BlockPos) -> bool {
        self.wild_plants.remove(pos)
    }

    /// 查询指定位置的自然植物状态。
    pub fn wild_plant(&self, pos: BlockPos) -> Option<WildPlantState> {
        self.wild_plants.view(pos)
    }

    /// 对指定位置的自然植物施用堆肥催熟。
    pub fn feed_wild(&mut self, pos: BlockPos, now: u64, seed: i64) -> CompostResult {
        self.wild_plants.compost(pos, now, seed)
    }

    /// 记下 `pos` 处刚采过的浆果丛，到时重新结果。
    pub fn pick_bush(&mut self, pos: BlockPos, now: u64, seed: i64) {
        self.plant_wild(pos, WildPlantKind::Berry, now, seed);
    }

    /// 核对并推进一步到期的自然植物；返回待写入的新方块编辑。
    pub fn wild_step(
        &mut self,
        pos: BlockPos,
        now: u64,
        seed: i64,
        wet: bool,
        name_at: &dyn Fn(BlockPos) -> Option<String>,
    ) -> Option<(BlockPos, &'static str)> {
        let state = self.wild_plants.view(pos)?;
        if state.due_ms > now {
            return None;
        }
        let wet_opt = (state.kind == WildPlantKind::Reed).then_some(wet);
        match growth_edit_checked(pos, state, wet_opt, name_at) {
            WildGrowthStep::Missing | WildGrowthStep::Done => {
                self.wild_plants.remove(pos);
                None
            }
            WildGrowthStep::Blocked(reason) => {
                self.wild_plants.mark_blocked(pos, now, seed, state, reason);
                None
            }
            WildGrowthStep::Grow(edit) => {
                if state.kind == WildPlantKind::Berry {
                    self.wild_plants.remove(pos);
                } else {
                    self.wild_plants
                        .reschedule_after_growth(pos, now, seed, state);
                }
                Some(edit)
            }
        }
    }

    /// 成熟收获并返回作物与确定性随机种子（1~2 粒，35% 概率掉 2 粒）。
    pub fn harvest_with_drops(&mut self, pos: BlockPos, seed: i64, now: u64) -> Option<CropDrops> {
        let cell = self.cell(pos).filter(|c| c.state.is_some())?;
        let mature = cell.state == Some(PlotState::Mature);
        let produce = self.harvest(pos, now)?;
        let seeds = if mature {
            1 + u32::from(roll_chance(
                seed as u64,
                pos_subject(pos.x, pos.y, pos.z),
                now,
                PURPOSE_HARVEST_SEED,
                350,
            ))
        } else {
            0
        };
        Some(CropDrops { produce, seeds })
    }

    /// 堆肥（含催熟）：养分 `< 100` 时先补 25；若原先或补后养分 `>= 75` 且作物生长中，
    /// 触发确定性催熟（55% 推进 1 阶段，45% 剩余时间减半）。
    pub fn feed_seeded(&mut self, pos: BlockPos, now: u64, seed: i64) -> (bool, CompostResult) {
        let Some(before) = self.cell(pos).filter(|c| c.state.is_some()) else {
            return (false, CompostResult::NotApplicable);
        };
        let fed = before.nutrient < 100 && self.run(now, format!("feed {}", cell_arg(pos)));
        let Some(after) = self.cell(pos) else {
            return (fed, CompostResult::NotApplicable);
        };
        let boost =
            if after.nutrient >= 75 && matches!(after.state, Some(PlotState::Growing { .. })) {
                let advance = roll_chance(
                    seed as u64,
                    pos_subject(pos.x, pos.y, pos.z),
                    now,
                    PURPOSE_COMPOST_BOOST,
                    550,
                );
                self.farm.boost_plot(pos_of(pos), now, advance)
            } else {
                CompostResult::NotApplicable
            };
        (fed || boost != CompostResult::NotApplicable, boost)
    }
}
