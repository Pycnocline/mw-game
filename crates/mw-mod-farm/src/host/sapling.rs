//! 树苗：种在泥土或草地上，经多阶段光照/水分驱动的确定性成长后长成树。
//! 宿主负责把方块写回自己的世界。

use super::light::has_growth_light;
use super::water::Grid;
use mw_crops::plant::{
    jittered_duration, pos_subject, roll_chance, CompostResult, PlantBlock, PURPOSE_COMPOST_BOOST,
    PURPOSE_SAPLING_PACING,
};
use mw_world::{BlockPos, Coord};
use mw_worldgen::land::Species;
use mw_worldgen::trees::planted_cells_varied;
use std::collections::BTreeMap;

/// 树苗成长的阶段总数。
pub const SAPLING_STAGES: u8 = 3;
/// 单个阶段的基础成长时间（毫秒）。
pub const SAPLING_STAGE_BASE_MS: u64 = 90_000;
/// 树苗空间受阻后的重试间隔基准（毫秒）。
pub const SAPLING_RETRY_MS: u64 = 15_000;
/// 树苗长成树需要的参考基础时间（毫秒）。
pub const SAPLING_GROW_MS: u64 = SAPLING_STAGES as u64 * SAPLING_STAGE_BASE_MS;

/// `(树苗方块, 原木方块, 树叶方块, 树种)`。树苗的物品名是方块名去掉 `base:`。
const SAPLINGS: [(&str, &str, &str, Species); 4] = [
    ("base:sapling_oak", "base:log", "base:leaves", Species::Oak),
    (
        "base:sapling_birch",
        "base:log_birch",
        "base:leaves_birch",
        Species::Birch,
    ),
    (
        "base:sapling_pine",
        "base:log_pine",
        "base:leaves_pine",
        Species::Pine,
    ),
    (
        "base:sapling_steam",
        "base:log_steam",
        "base:leaves_steam",
        Species::Steam,
    ),
];

/// 全部树苗方块名。
pub fn sapling_blocks() -> impl Iterator<Item = &'static str> {
    SAPLINGS.iter().map(|s| s.0)
}

/// 判断方块名是否是已登记的树苗。
pub fn is_sapling_block(name: &str) -> bool {
    SAPLINGS.iter().any(|s| s.0 == name)
}

/// 手持这个物品能种下的树苗方块。
pub fn sapling_for_item(item: &str) -> Option<&'static str> {
    sapling_blocks().find(|b| b.strip_prefix("base:") == Some(item))
}

/// 长成一棵树要改的格子（支持按 `salt` 生成确定性树形变化）。
///
/// `name_at` 给出某格的方块名，区块没读入返回 `None`。
/// 树干位置被别的东西挡住时返回 `None`，树叶只填空气。
pub fn grow_edits_varied(
    seed: i64,
    salt: u64,
    pos: BlockPos,
    sapling: &str,
    name_at: &dyn Fn(BlockPos) -> Option<String>,
) -> Option<Vec<(BlockPos, &'static str)>> {
    let &(_, log, leaves, species) = SAPLINGS.iter().find(|s| s.0 == sapling)?;
    let (logs, crown) = planted_cells_varied(seed, salt, pos.x, pos.y, pos.z, species);
    let at = |c: [Coord; 3]| BlockPos::new(c[0], c[1], c[2]);
    let open = |n: &str| n == "base:air" || n.starts_with("base:leaves");
    let mut edits = Vec::new();
    for cell in logs.into_iter().map(at) {
        if cell != pos && !name_at(cell).is_some_and(|n| open(&n)) {
            return None;
        }
        edits.push((cell, log));
    }
    for cell in crown.into_iter().map(at) {
        if !edits.iter().any(|e| e.0 == cell) && name_at(cell).as_deref() == Some("base:air") {
            edits.push((cell, leaves));
        }
    }
    Some(edits)
}

/// 长成一棵树要改的格子（默认 `salt = 0`）。
pub fn grow_edits(
    seed: i64,
    pos: BlockPos,
    sapling: &str,
    name_at: &dyn Fn(BlockPos) -> Option<String>,
) -> Option<Vec<(BlockPos, &'static str)>> {
    grow_edits_varied(seed, 0, pos, sapling, name_at)
}

/// 单棵树苗的持久化生长状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaplingState {
    /// 种植时的游戏时间（毫秒），也用作树形变化的盐值。
    pub planted_ms: u64,
    /// 当前生长阶段（`0..SAPLING_STAGES`）。
    pub stage: u8,
    /// 当前阶段到期时刻（毫秒）。
    pub due_ms: u64,
    /// 当前受阻原因。
    pub blocked: Option<PlantBlock>,
}

fn stage_duration(seed: i64, pos: BlockPos, stage: u8, at: u64, wet: bool) -> u64 {
    let base = jittered_duration(
        SAPLING_STAGE_BASE_MS,
        seed as u64,
        pos_subject(pos.x, pos.y, pos.z),
        (u64::from(stage) << 32) ^ at,
        PURPOSE_SAPLING_PACING,
        70,
        130,
    );
    if wet {
        (base.saturating_mul(80) / 100).max(1)
    } else {
        base
    }
}

/// 还没长成的树苗：位置到生长状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saplings(pub(super) BTreeMap<BlockPos, SaplingState>);

impl Saplings {
    /// 以指定世界种子记录刚种下的树苗。
    pub fn plant_seeded(&mut self, pos: BlockPos, now: u64, seed: i64) {
        let dur = stage_duration(seed, pos, 0, now, false);
        self.0.insert(
            pos,
            SaplingState {
                planted_ms: now,
                stage: 0,
                due_ms: now.saturating_add(dur),
                blocked: None,
            },
        );
    }
    /// 冻结不在模拟范围内的树苗，把当前阶段到期时刻顺延 `dt_ms` 以保留剩余进度。
    pub fn defer_inactive(&mut self, dt_ms: u64, active: impl Fn(BlockPos) -> bool) {
        if dt_ms == 0 {
            return;
        }
        for (&p, state) in &mut self.0 {
            if !active(p) {
                state.due_ms = state.due_ms.saturating_add(dt_ms);
            }
        }
    }

    /// 兼容入口：以种子 0 记录刚种下的树苗。
    pub fn plant(&mut self, pos: BlockPos, now: u64) {
        self.plant_seeded(pos, now, 0);
    }

    /// 移除指定位置的树苗，返回原本是否存在。
    pub fn remove(&mut self, pos: BlockPos) -> bool {
        self.0.remove(&pos).is_some()
    }

    /// 读取指定位置的树苗状态。
    pub fn view(&self, pos: BlockPos) -> Option<SaplingState> {
        self.0.get(&pos).copied()
    }

    /// 成树空间受阻时保留原种植时间与最后阶段，短间隔后重试。
    pub fn defer_blocked(&mut self, pos: BlockPos, now: u64, seed: i64, state: SaplingState) {
        let retry = jittered_duration(
            SAPLING_RETRY_MS,
            seed as u64,
            pos_subject(pos.x, pos.y, pos.z),
            now,
            PURPOSE_SAPLING_PACING,
            80,
            120,
        );
        self.0.insert(
            pos,
            SaplingState {
                planted_ms: state.planted_ms,
                stage: SAPLING_STAGES - 1,
                due_ms: now.saturating_add(retry),
                blocked: Some(PlantBlock::Space),
            },
        );
    }

    /// 推进所有已加载区块的树苗，返回到期成树的 `(坐标, 种植时刻)` 列表。
    pub fn step_all(
        &mut self,
        now: u64,
        seed: i64,
        grid: &dyn Grid,
        wet_at: impl Fn(BlockPos) -> bool,
    ) -> Vec<(BlockPos, u64)> {
        self.step_all_in(now, seed, grid, |_| true, wet_at)
    }

    /// 推进所有已加载且满足 `active` 的树苗，返回到期成树的 `(坐标, 种植时刻)` 列表。
    pub fn step_all_in(
        &mut self,
        now: u64,
        seed: i64,
        grid: &dyn Grid,
        active: impl Fn(BlockPos) -> bool,
        wet_at: impl Fn(BlockPos) -> bool,
    ) -> Vec<(BlockPos, u64)> {
        let mut due = Vec::new();
        let mut finished = Vec::new();
        for (&pos, state) in &mut self.0 {
            if !active(pos) || grid.chunk(pos.chunk()).is_none() {
                continue;
            }
            if !has_growth_light(grid, pos) {
                state.blocked = Some(PlantBlock::Dark);
                continue;
            }
            let wet = wet_at(pos);
            if state.blocked == Some(PlantBlock::Dark) {
                state.blocked = None;
                if state.due_ms <= now {
                    let dur = stage_duration(seed, pos, state.stage, now, wet);
                    state.due_ms = now.saturating_add(dur);
                }
            }
            while state.due_ms <= now {
                state.blocked = None;
                if state.stage + 1 >= SAPLING_STAGES {
                    due.push((pos, state.planted_ms));
                    finished.push(pos);
                    break;
                }
                let at = state.due_ms;
                state.stage += 1;
                let dur = stage_duration(seed, pos, state.stage, at, wet);
                match at.checked_add(dur) {
                    Some(next) => state.due_ms = next,
                    None => {
                        state.due_ms = u64::MAX;
                        break;
                    }
                }
            }
        }
        for pos in finished {
            self.0.remove(&pos);
        }
        due
    }

    /// 对树苗施用堆肥催熟：60% 立刻推进 1 阶段，40% 剩余时间减半（至少减 20 秒，夹紧到 `now`）。
    pub fn compost(&mut self, pos: BlockPos, now: u64, seed: i64) -> CompostResult {
        let Some(state) = self.0.get_mut(&pos) else {
            return CompostResult::NotApplicable;
        };
        if state.blocked == Some(PlantBlock::Dark) {
            return CompostResult::NotApplicable;
        }
        let advance = roll_chance(
            seed as u64,
            pos_subject(pos.x, pos.y, pos.z),
            now,
            PURPOSE_COMPOST_BOOST,
            600,
        );
        if advance {
            state.blocked = None;
            if state.stage + 1 >= SAPLING_STAGES {
                state.due_ms = now;
            } else {
                state.stage += 1;
                let dur = stage_duration(seed, pos, state.stage, now, false);
                state.due_ms = now.saturating_add(dur);
            }
            CompostResult::AdvancedStage
        } else {
            let rem = state.due_ms.saturating_sub(now);
            if rem == 0 {
                return CompostResult::NotApplicable;
            }
            let cut = rem.div_ceil(2).max(20_000).min(rem);
            state.due_ms = state.due_ms.saturating_sub(cut).max(now);
            CompostResult::Shortened(cut)
        }
    }
}

#[cfg(test)]
mod tests;
