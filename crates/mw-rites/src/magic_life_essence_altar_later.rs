//! 生质祭坛（后续批）：保鲜箱、便携祭坛、陶罐、区域装置、宝珠符文与五种刻印的生质扣费。
//!
//! 数值只取登记册说明列（均为“提议”）。生质账户由宿主持有，本模块只接收账户毫升数并按规则扣费；
//! 全部整数，随机只来自调用方给的种子，只看游戏毫秒。

use crate::{millis, RiteError};
use std::collections::BTreeMap;

/// 保鲜箱格数。
pub const STASIS_SLOTS: u32 = 27;
/// 便携祭坛储量（毫升）。
pub const PORTABLE_CAP_ML: u32 = 2_000;
/// 便携祭坛灌注速度（毫升每秒）。
pub const PORTABLE_SPEED_PER_S: u32 = 10;
/// 陶罐容量（毫升）。
pub const JAR_ML: u32 = 1_000;
/// 区域催长装置的周期（游戏毫秒）。
pub const GROWER_PERIOD_MS: u64 = 10_000;
/// 区域催长装置每次扣的生质（毫升）。
pub const GROWER_COST_ML: u32 = 3;
/// 区域放置与整地装置的范围边长（格）。
pub const AREA_SIDE: i32 = 9;
/// 宝珠符文每枚提高的账户上限百分比。
pub const ORB_RUNE_PCT: u32 = 10;
/// 宝珠符文至多生效的枚数。
pub const ORB_RUNE_MAX: u32 = 4;
/// 速采刻印每秒扣的生质（毫升）。
pub const HASTE_ML_PER_S: u32 = 2;
/// 速采刻印的采掘速度加成（百分数）。
pub const HASTE_BONUS_PCT: u32 = 20;
/// 压缩刻印一次压的同种物品数。
pub const COMPRESS_COUNT: u32 = 9;

/// 刻印的单次点击费用（毫升）：压缩 1、照明 1、催长 5、注水 2；速采按秒扣，不在此列。
pub fn click_cost_ml(sigil: &str) -> Option<u32> {
    match sigil {
        "base:sigil_compress" | "base:sigil_light" => Some(1),
        "base:sigil_grow" => Some(5),
        "base:sigil_water" => Some(2),
        _ => None,
    }
}

/// 从账户扣 `cost` 毫升；不足则一点不扣并返回缺口。
pub fn spend(balance_ml: &mut u32, cost: u32) -> Result<(), RiteError> {
    if *balance_ml < cost {
        return Err(RiteError::Insufficient(cost - *balance_ml));
    }
    *balance_ml -= cost;
    Ok(())
}

/// 保鲜箱内的物品腐烂时钟：箱内不前进，箱外照常前进 `dt_ms`。
pub fn spoil_advance(dt_ms: u64, in_stasis: bool) -> u64 {
    if in_stasis {
        0
    } else {
        dt_ms
    }
}

/// 反应釜能否自动取用该物品：放入保鲜箱的食物不能，需手动取出。
pub fn reactor_may_take(in_stasis: bool) -> bool {
    !in_stasis
}

/// 便携祭坛：储量 2,000 毫升、灌注每秒 10 毫升，无符文位，可整体搬运。
/// 先用储量，储量用完后受外部供给速度限制，与固定祭坛同一算法。
pub fn portable_run_ms(cost_ml: u32, stored: u32, inflow_per_s: u32) -> u64 {
    let fast = stored.min(PORTABLE_CAP_ML).min(cost_ml);
    if inflow_per_s >= PORTABLE_SPEED_PER_S {
        return millis(cost_ml, PORTABLE_SPEED_PER_S);
    }
    millis(fast, PORTABLE_SPEED_PER_S).saturating_add(millis(cost_ml - fast, inflow_per_s))
}

/// 陶罐能装的液体：首件阶段只有水与生质。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Liquid {
    /// 水。
    Water,
    /// 生质。
    Biomass,
}

/// 陶罐：装 1,000 毫升一种液体。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Jar {
    held: Option<(Liquid, u32)>,
}

impl Jar {
    /// 装入液体，返回实际装入量；罐里已有别种液体则拒绝，满了装不进的部分留在外面。
    pub fn fill(&mut self, liquid: Liquid, ml: u32) -> Result<u32, RiteError> {
        let (kind, have) = self.held.unwrap_or((liquid, 0));
        if kind != liquid {
            return Err(RiteError::Refused("陶罐只能装一种液体".into()));
        }
        let put = ml.min(JAR_ML - have);
        self.held = (have + put > 0).then_some((kind, have + put));
        Ok(put)
    }

    /// 倒出最多 `ml` 毫升，返回倒出量；倒空后罐可换装别种。
    pub fn pour(&mut self, ml: u32) -> u32 {
        let Some((kind, have)) = self.held else {
            return 0;
        };
        let out = ml.min(have);
        self.held = (have > out).then_some((kind, have - out));
        out
    }

    /// 当前内容。
    pub fn contents(&self) -> Option<(Liquid, u32)> {
        self.held
    }
}

/// 区域催长装置：每 10 秒随机让一株作物推进 1 个生长阶段，每次扣 3 毫升；账户不足时暂停等待。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grower {
    seed: u64,
    timer_ms: u64,
    ticks: u64,
}

impl Grower {
    /// 以种子建装置；同种子同输入得到同样的挑选结果。
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            timer_ms: 0,
            ticks: 0,
        }
    }

    fn pick(&self, n: usize) -> usize {
        let mut z = self.seed ^ self.ticks.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    /// 经过 `dt_ms` 毫秒，范围内有 `crops` 株作物；返回本次被推进的作物下标。
    /// 到点却没有作物或账户不足时不扣费，周期停在“已到点”，条件满足的下一步再动，不会补算积压。
    pub fn step(&mut self, dt_ms: u64, balance_ml: &mut u32, crops: usize) -> Vec<usize> {
        self.timer_ms += dt_ms;
        let mut out = Vec::new();
        while self.timer_ms >= GROWER_PERIOD_MS && crops > 0 && *balance_ml >= GROWER_COST_ML {
            self.timer_ms -= GROWER_PERIOD_MS;
            *balance_ml -= GROWER_COST_ML;
            out.push(self.pick(crops));
            self.ticks += 1;
        }
        self.timer_ms = self.timer_ms.min(GROWER_PERIOD_MS);
        out
    }
}

/// 偏移是否在 9×9×9 范围内（以装置为中心，每轴 ±4 格）。
pub fn in_area(dx: i32, dy: i32, dz: i32) -> bool {
    let h = AREA_SIDE / 2;
    [dx, dy, dz].iter().all(|d| d.abs() <= h)
}

/// 补缺或整地的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaRun {
    /// 实际放下的方块数。
    pub placed: u32,
    /// 缺料暂停时每种方块还缺的数量；空表示做完。
    pub missing: BTreeMap<String, u32>,
}

/// 放置装置：按预设卡的缺口清单从容器取料补缺；容器不够就放能放的，缺料暂停并说明。
pub fn place_missing(
    need: &BTreeMap<String, u32>,
    container: &mut BTreeMap<String, u32>,
) -> AreaRun {
    let mut run = AreaRun {
        placed: 0,
        missing: BTreeMap::new(),
    };
    for (block, &n) in need {
        let have = container.get(block).copied().unwrap_or(0);
        let put = n.min(have);
        if put > 0 {
            *container.get_mut(block).unwrap() -= put;
            run.placed += put;
        }
        if put < n {
            run.missing.insert(block.clone(), n - put);
        }
    }
    run
}

/// 整地装置对一列的处理：当前高度到目标高度，返回（要挖走的方块数，要补的方块数）。
pub fn level_column(current: i32, target: i32) -> (u32, u32) {
    (
        current.saturating_sub(target).max(0) as u32,
        target.saturating_sub(current).max(0) as u32,
    )
}

/// 整地补方块：从容器取 `fill` 个同种方块，不够则放能放的并报告缺口。
pub fn level_fill(block: &str, fill: u32, container: &mut BTreeMap<String, u32>) -> AreaRun {
    place_missing(&BTreeMap::from([(block.to_owned(), fill)]), container)
}

/// 宝珠符文：每枚把账户上限提高 10%，至多 4 枚生效，按基础上限计算、向下取整。
pub fn orb_rune_cap(base_cap_ml: u32, runes: u32) -> u32 {
    base_cap_ml + base_cap_ml * ORB_RUNE_PCT * runes.min(ORB_RUNE_MAX) / 100
}

/// 速采刻印：手持启用，每秒扣 2 毫升，采掘速度 +20%，账户不足自动关闭。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Haste {
    on: bool,
    carry_milli: u32,
}

impl Haste {
    /// 启用；账户不足 1 秒用量时拒绝。
    pub fn enable(&mut self, balance_ml: u32) -> Result<(), RiteError> {
        if balance_ml < HASTE_ML_PER_S {
            return Err(RiteError::Insufficient(HASTE_ML_PER_S - balance_ml));
        }
        self.on = true;
        Ok(())
    }

    /// 经过 `dt_ms` 毫秒，按每秒 2 毫升扣费（零头累计）；扣不起时关闭。返回是否仍开着。
    pub fn step(&mut self, dt_ms: u64, balance_ml: &mut u32) -> bool {
        if !self.on {
            return false;
        }
        let milli = u64::from(self.carry_milli) + dt_ms * u64::from(HASTE_ML_PER_S);
        let due = (milli / 1000) as u32;
        if due > *balance_ml {
            *balance_ml = 0;
            self.on = false;
            self.carry_milli = 0;
            return false;
        }
        *balance_ml -= due;
        self.carry_milli = (milli % 1000) as u32;
        true
    }

    /// 采掘速度（千分比）：开着 1,200，否则 1,000。
    pub fn speed_permille(&self) -> u32 {
        1_000 + if self.on { HASTE_BONUS_PCT * 10 } else { 0 }
    }
}

/// 压缩刻印一次点击：背包里有至少 9 个同种可压缩物才压成 1 个方块并扣 1 毫升。
/// 返回（压出的方块数，剩余物品数）；条件不满足时不扣费。
pub fn compress(items: u32, balance_ml: &mut u32) -> Result<(u32, u32), RiteError> {
    if items < COMPRESS_COUNT {
        return Err(RiteError::Refused("不足 9 个".into()));
    }
    spend(balance_ml, 1)?;
    Ok((1, items - COMPRESS_COUNT))
}

/// 注水刻印一次点击（放置或收回水源）：高温区内不可用，否则扣 2 毫升。
pub fn water_click(balance_ml: &mut u32, in_hot_zone: bool) -> Result<(), RiteError> {
    if in_hot_zone {
        return Err(RiteError::Refused("高温区内不可用".into()));
    }
    spend(balance_ml, 2)
}
