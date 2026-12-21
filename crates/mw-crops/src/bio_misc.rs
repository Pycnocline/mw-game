//! 农业与饮食零散规则：饮食多样与营养增益、饮食强度预设、厨具容量、气候探针读数、图鉴显示。
//!
//! 整数运算，只依赖游戏时间与传入的存货；同样输入得到同样结果。
//! 增益百分数相加，由接线层决定作用到哪个属性。

use mw_genome::Climate;
use std::collections::BTreeSet;

/// 饮食多样统计的最近进食次数。
pub const VARIETY_WINDOW: usize = 12;
/// 营养增益的最低营养值。
pub const NUTRIENT_MIN: u32 = 50;
/// 橱柜储物格数。
pub const CABINET_SLOTS: usize = 18;
/// 水槽容量，单位 1/4 份（8 份）。
pub const SINK_CAPACITY_QUARTERS: u32 = 32;
/// “煮”工艺每次用水，单位 1/4 份（1/4 份）。
pub const BOIL_WATER_QUARTERS: u32 = 1;

/// 各项增益百分数，可相加。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    /// 自然回复速度。
    pub regen_pct: i32,
    /// 手工制作与采掘速度（饮食多样给出）。
    pub craft_mine_pct: i32,
    /// 手工制作速度（营养均衡给出）。
    pub craft_speed_pct: i32,
    /// 移动速度。
    pub move_pct: i32,
    /// 近战伤害。
    pub melee_pct: i32,
    /// 摔落伤害。
    pub fall_pct: i32,
}

impl Effects {
    /// 逐项相加。
    pub fn combine(self, o: Effects) -> Effects {
        Effects {
            regen_pct: self.regen_pct + o.regen_pct,
            craft_mine_pct: self.craft_mine_pct + o.craft_mine_pct,
            craft_speed_pct: self.craft_speed_pct + o.craft_speed_pct,
            move_pct: self.move_pct + o.move_pct,
            melee_pct: self.melee_pct + o.melee_pct,
            fall_pct: self.fall_pct + o.fall_pct,
        }
    }
}

/// 最近 12 次进食（最新在末尾）中不同菜品的种数。
pub fn distinct_dishes(meals: &[&str]) -> usize {
    let from = meals.len().saturating_sub(VARIETY_WINDOW);
    meals[from..].iter().collect::<BTreeSet<_>>().len()
}

/// 饮食多样档位：4 至 6 种为一档，7 至 9 种为二档，10 种及以上为三档，少于 4 种为 0。
pub fn variety_tier(distinct: usize) -> u8 {
    match distinct {
        0..=3 => 0,
        4..=6 => 1,
        7..=9 => 2,
        _ => 3,
    }
}

/// 饮食多样增益。二档“另加”按在一档的自然回复之上叠加手工制作与采掘 +5% 理解（见分片说明）。
pub fn variety_effects(tier: u8) -> Effects {
    let (regen_pct, craft_mine_pct) = match tier {
        1 => (10, 0),
        2 => (10, 5),
        3 => (20, 10),
        _ => (0, 0),
    };
    Effects {
        regen_pct,
        craft_mine_pct,
        ..Effects::default()
    }
}

/// 四类营养：谷物、蔬果、肉蛋、乳品。
pub type Nutrients = [u32; 4];

/// 营养增益：每类不低于 50 各给一项，四类都不低于 50 另加营养均衡。
pub fn nutrient_effects(n: Nutrients) -> Effects {
    let on = n.map(|v| v >= NUTRIENT_MIN);
    let mut e = Effects::default();
    if on[0] {
        e.move_pct += 5;
    }
    if on[1] {
        e.regen_pct += 10;
    }
    if on[2] {
        e.melee_pct += 10;
    }
    if on[3] {
        e.fall_pct -= 20;
    }
    if on.iter().all(|b| *b) {
        e.craft_speed_pct += 5;
    }
    e
}

/// 饮食强度预设。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DietPreset {
    /// 轻松（默认）：不启用饱腹值。
    Relaxed,
    /// 标准：饱腹每 4 分钟降 1 点，为 0 时停止自然回复。
    Standard,
    /// 严格：饱腹每 2 分钟降 1 点，菜品饱足值 75%，作物与饲养周期 150%。
    Strict,
}

impl DietPreset {
    /// 饱腹每降 1 点的游戏毫秒数；不启用饱腹为空。
    pub fn decay_ms(self) -> Option<u64> {
        match self {
            Self::Relaxed => None,
            Self::Standard => Some(240_000),
            Self::Strict => Some(120_000),
        }
    }
    /// 饱腹为 0 时是否停止自然回复；说明列只对标准写明，其余为空。
    pub fn regen_stops_at_zero(self) -> Option<bool> {
        matches!(self, Self::Standard).then_some(true)
    }
    /// 菜品饱足值的百分比。
    pub fn satiety_percent(self) -> u32 {
        if self == Self::Strict {
            75
        } else {
            100
        }
    }
    /// 作物与饲养周期的节奏百分比，可直接传给 `stage_ms`。
    pub fn pacing_percent(self) -> u32 {
        if self == Self::Strict {
            150
        } else {
            100
        }
    }
}

/// 经过 `elapsed_ms` 后的饱腹值；不启用饱腹的预设返回空。
pub fn satiety_after(p: DietPreset, start: u32, elapsed_ms: u64) -> Option<u32> {
    let lost = elapsed_ms / p.decay_ms()?;
    Some(u64::from(start).saturating_sub(lost) as u32)
}

/// 菜品饱足值按预设折算，向下取整（说明列未写舍入，见分片说明）。
pub fn dish_satiety(p: DietPreset, base: u32) -> u32 {
    base * p.satiety_percent() / 100
}

/// 自然回复是否生效：标准预设饱腹为 0 时停止，其余预设照常。
pub fn regen_active(p: DietPreset, satiety: Option<u32>) -> bool {
    !(p.regen_stops_at_zero() == Some(true) && satiety == Some(0))
}

/// 水槽煮一次后的存水（1/4 份）；不足一次用量返回空。
pub fn sink_boil(water_quarters: u32) -> Option<u32> {
    water_quarters.checked_sub(BOIL_WATER_QUARTERS)
}

/// 向水槽注入后的存水，封顶 8 份。
pub fn sink_fill(water_quarters: u32, add_quarters: u32) -> u32 {
    water_quarters
        .saturating_add(add_quarters)
        .min(SINK_CAPACITY_QUARTERS)
}

/// 气候探针读数：温度带与湿度带名称。
pub fn probe_bands(c: Climate) -> (&'static str, &'static str) {
    let t = ["寒", "凉", "温", "暖", "炽"];
    let h = ["干", "常", "湿"];
    (
        t[usize::from(c.temp).min(4)],
        h[usize::from(c.humid).min(2)],
    )
}

/// 繁育图鉴中一格的显示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasCell {
    /// 亲本未全部鉴定：不显示该突变行。
    Hidden,
    /// 该行显示，但产物尚未得到：问号。
    Unknown,
    /// 该行显示，产物已得到。
    Shown,
}

/// 图鉴显示：两个亲本都鉴定过才显示对应突变行，未得到的产物显示为问号。
pub fn atlas_cell(parent_a_known: bool, parent_b_known: bool, product_obtained: bool) -> AtlasCell {
    match (parent_a_known && parent_b_known, product_obtained) {
        (false, _) => AtlasCell::Hidden,
        (true, false) => AtlasCell::Unknown,
        (true, true) => AtlasCell::Shown,
    }
}

/// 性状读取器可读取的对象：种子袋、蜂群、树苗。
pub fn scanner_reads(subject: &str) -> bool {
    matches!(subject, "seed_bag" | "bee_colony" | "sapling")
}
