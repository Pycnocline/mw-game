//! 植物生长的确定性随机与通用结果类型。
//!
//! 全部随机经由 [`mw_genome::roll`] 派生，只依赖种子、对象键、事件键与用途常量，
//! 不使用墙钟或非确定性随机数源。

use crate::growth::Phase;
use crate::{CropTable, Plot};
use mw_genome::{purpose, roll, RollKey, ROLL_RANGE};

/// 作物每阶段生长耗时的随机抖动用途。
pub const PURPOSE_CROP_PACING: u32 = purpose::CROPS | 0x0100;
/// 树苗成长耗时的随机抖动用途。
pub const PURPOSE_SAPLING_PACING: u32 = purpose::CROPS | 0x0101;
/// 野生植物自然生长耗时的随机抖动用途。
pub const PURPOSE_WILD_PACING: u32 = purpose::CROPS | 0x0102;
/// 堆肥催熟效果判定用途。
pub const PURPOSE_COMPOST_BOOST: u32 = purpose::CROPS | 0x0103;
/// 收获时额外掉种判定用途。
pub const PURPOSE_HARVEST_SEED: u32 = purpose::CROPS | 0x0104;
/// 野生植物生长高度判定用途。
pub const PURPOSE_WILD_HEIGHT: u32 = purpose::CROPS | 0x0105;
/// 树苗长成形态与修剪变化用途。
pub const PURPOSE_TREE_VARIATION: u32 = purpose::CROPS | 0x0106;

fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// 将三维方块坐标混合为稳定的 64 位对象键，令邻近坐标均匀分散。
pub fn pos_subject(x: mw_coord::Coord, y: mw_coord::Coord, z: mw_coord::Coord) -> u64 {
    let h = mix64(x as i64 as u64);
    let h = mix64(h ^ (y as i64 as u64));
    mix64(h ^ (z as i64 as u64))
}

/// 在闭区间 `[min_pct, max_pct]` 内生成确定性百分比。
///
/// 当 `min_pct >= max_pct` 时直接返回 `min_pct`。
pub fn jitter_percent(
    seed: u64,
    subject: u64,
    event: u64,
    purpose: u32,
    min_pct: u32,
    max_pct: u32,
) -> u32 {
    if min_pct >= max_pct {
        return min_pct;
    }
    let r = roll(RollKey {
        seed,
        subject,
        event,
        purpose,
    });
    let span = u128::from(max_pct - min_pct) + 1;
    let offset = (u128::from(r) * span) / u128::from(ROLL_RANGE);
    min_pct + offset as u32
}

/// 按确定性随机百分比缩放基准时长（毫秒），结果至少为 `1` 且溢出时饱和到 `u64::MAX`。
pub fn jittered_duration(
    base_ms: u64,
    seed: u64,
    subject: u64,
    event: u64,
    purpose: u32,
    min_pct: u32,
    max_pct: u32,
) -> u64 {
    let pct = jitter_percent(seed, subject, event, purpose, min_pct, max_pct);
    let scaled = u128::from(base_ms) * u128::from(pct) / 100;
    scaled.min(u128::from(u64::MAX)) as u64 | u64::from(scaled == 0)
}

/// 按千分比 `permille` 做确定性概率判定。
///
/// `permille >= 1000` 恒返回 `true`，`permille == 0` 恒返回 `false`。
pub fn roll_chance(seed: u64, subject: u64, event: u64, purpose: u32, permille: u16) -> bool {
    if permille >= 1000 {
        return true;
    }
    if permille == 0 {
        return false;
    }
    let r = roll(RollKey {
        seed,
        subject,
        event,
        purpose,
    });
    u32::from(r) < u32::from(permille) * 10
}

/// 植株（如树苗或野生植物）受阻的通用原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantBlock {
    /// 光照不足。
    Dark,
    /// 生长空间被占用。
    Space,
    /// 缺水或湿度不足。
    Dry,
    /// 土壤类型或肥力不合。
    Soil,
}

/// 对生长中地块施用堆肥催熟的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompostResult {
    /// 当前状态不可催熟（已成熟、已阻塞或未开长）。
    NotApplicable,
    /// 立刻推进了一个生长阶段（可能已直接成熟）。
    AdvancedStage,
    /// 缩短了当前阶段的剩余等待时间（毫秒）。
    Shortened(u64),
}

impl Plot {
    /// 对正在生长且未阻塞的地块施用堆肥催熟。
    ///
    /// - `advance_stage == true`：将当前阶段到期时刻置为 `now_ms` 并立刻完成；
    ///   若为最后阶段则直接成熟，否则停留在下一阶段待开长（`Phase::Start`）。
    /// - `advance_stage == false`：将剩余时间减半（向上取整缩短量，新到期时刻 `>= now_ms`）。
    /// - 其余状态返回 [`CompostResult::NotApplicable`]。
    pub fn apply_compost_boost(
        &mut self,
        now_ms: u64,
        t: &CropTable,
        advance_stage: bool,
    ) -> CompostResult {
        if self.blocked.is_some() || self.growth.phase != Phase::Growing || now_ms >= self.growth.at
        {
            return CompostResult::NotApplicable;
        }
        if advance_stage {
            let def = &t.defs[self.growth.crop as usize];
            self.growth.at = now_ms;
            self.growth.complete(def);
            CompostResult::AdvancedStage
        } else {
            let rem = self.growth.at - now_ms;
            let saved = rem.div_ceil(2);
            self.growth.at -= saved;
            CompostResult::Shortened(saved)
        }
    }
}
