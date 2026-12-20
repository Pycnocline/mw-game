//! 育种基因：林木树苗的适生温度带、蜂种产物、蜂箱周期、鉴定台、野生蜂巢、气候罩与农区尺寸的规则。
//!
//! 时间只取调用方给的游戏毫秒；产出以千分件累计，份量以 1/4 份为单位，全部为整数运算。

#![deny(missing_docs)]

use crate::{inherit, Accum, Climate, Genome, GenomeError, Roller, Schema, Window};

/// 原生木树苗携带的五个基因位，按顺序：品种、生长、结果、材积、耐温。
pub const TREE_LOCI: [&str; 5] = ["species", "growth", "fruit", "volume", "temp_tol"];
/// 蜂群个体携带的基因位数。
pub const BEE_LOCI: usize = 6;
/// 木制蜂箱的周期，毫秒。
pub const APIARY_WOOD_CYCLE_MS: u64 = 20_000;
/// 鉴定台每次消耗的蜂蜜，单位 1/4 份。
pub const IDENTIFY_HONEY_QUARTERS: u32 = 1;
/// 农场管理器农区的最小边长，格。
pub const FARM_SIDE_MIN: u8 = 5;
/// 农场管理器农区的最大边长，格。
pub const FARM_SIDE_MAX: u8 = 15;

/// 校验树的基因表恰为五个基因位且顺序符合 [`TREE_LOCI`]。
pub fn tree_schema_ok(s: &Schema) -> bool {
    s.loci.len() == TREE_LOCI.len() && s.loci.iter().zip(TREE_LOCI).all(|(l, id)| l.id == id)
}

/// 新增的四个树种。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tree {
    /// 树脂树。
    Resin,
    /// 果木。
    Fruit,
    /// 寒杉。
    Frost,
    /// 暖榈。
    Palm,
}

impl Tree {
    /// 树苗的物品标识。
    pub fn sapling_id(self) -> &'static str {
        match self {
            Self::Resin => "base:sapling_resin",
            Self::Fruit => "base:sapling_fruit",
            Self::Frost => "base:sapling_frost",
            Self::Palm => "base:sapling_palm",
        }
    }
    /// 原木的方块标识。
    pub fn log_id(self) -> &'static str {
        match self {
            Self::Resin => "base:log_resin",
            Self::Fruit => "base:log_fruit",
            Self::Frost => "base:log_frost",
            Self::Palm => "base:log_palm",
        }
    }
    /// 树叶的方块标识。
    pub fn leaves_id(self) -> &'static str {
        match self {
            Self::Resin => "base:leaves_resin",
            Self::Fruit => "base:leaves_fruit",
            Self::Frost => "base:leaves_frost",
            Self::Palm => "base:leaves_palm",
        }
    }
    /// 适生温度带（含两端）：寒 0、凉 1、温 2、暖 3、炽 4。
    pub fn band(self) -> (u8, u8) {
        match self {
            Self::Resin | Self::Palm => (3, 4),
            Self::Fruit => (1, 3),
            Self::Frost => (0, 1),
        }
    }
    /// 耐温中心档，容差一档：树脂树与暖榈为暖，果木为温，寒杉为寒。
    pub fn temp_window(self) -> Window {
        let temp = match self {
            Self::Resin | Self::Palm => 3,
            Self::Fruit => 2,
            Self::Frost => 0,
        };
        Window {
            temp,
            temp_tol: 1,
            humid: 1,
            humid_tol: 2,
        }
    }
    /// 要求的最低湿度档；仅树脂树要求湿润区（2），其余未限定。
    pub fn humid_min(self) -> Option<u8> {
        (self == Self::Resin).then_some(2)
    }
    /// 在该气候下能否生长：温度带内，且满足湿度下限。
    pub fn grows_in(self, c: Climate) -> bool {
        let (lo, hi) = self.band();
        (lo..=hi).contains(&c.temp) && self.humid_min().is_none_or(|h| c.humid >= h)
    }
    /// 主要产出的角色名：树脂、野果、木材、纤维。
    pub fn main_output(self) -> &'static str {
        match self {
            Self::Resin => "resin",
            Self::Fruit => "wild_fruit",
            Self::Frost => "wood",
            Self::Palm => "fiber",
        }
    }
}

/// 树叶被授粉后下次收获掉落的混合树苗：双亲各取一份等位。
pub fn mixed_sapling(
    s: &Schema,
    leaf_tree: &Genome,
    pollen: &Genome,
    r: &mut dyn Roller,
) -> Genome {
    inherit(s, leaf_tree, pollen, r)
}

/// 蜂种。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breed {
    /// 原野，显性。
    Field,
    /// 林荫，显性。
    Shade,
    /// 花蜜，隐性，由原野与林荫突变得到。
    Nectar,
}

impl Breed {
    /// 品种产物蜂巢的物品标识。
    pub fn comb_id(self) -> &'static str {
        match self {
            Self::Field => "base:comb_field",
            Self::Shade => "base:comb_shade",
            Self::Nectar => "base:comb_nectar",
        }
    }
    /// 中心温湿档：原野 温/常，林荫 凉/湿，花蜜 暖/常。
    pub fn center(self) -> Climate {
        match self {
            Self::Field => Climate { temp: 2, humid: 1 },
            Self::Shade => Climate { temp: 1, humid: 2 },
            Self::Nectar => Climate { temp: 3, humid: 1 },
        }
    }
    /// 每周期蜂巢的基础产出，千分件。
    pub fn comb_milli(self) -> u32 {
        match self {
            Self::Field => 400,
            Self::Shade => 350,
            Self::Nectar => 300,
        }
    }
    /// 每周期蜂胶产出，千分件；仅花蜜品种有。
    pub fn propolis_milli(self) -> u32 {
        if self == Self::Nectar {
            100
        } else {
            0
        }
    }
}

/// 一只工作中的蜂王：母蜂与雄蜂的基因组。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queen {
    /// 母蜂基因组。
    pub princess: Genome,
    /// 雄蜂基因组。
    pub drone: Genome,
}

/// 木制蜂箱放入一只母蜂和一只雄蜂，合成蜂王；基因组必须符合基因表。
pub fn form_queen(s: &Schema, princess: Genome, drone: Genome) -> Result<Queen, GenomeError> {
    princess.validate(s)?;
    drone.validate(s)?;
    Ok(Queen { princess, drone })
}

/// 从 `started_ms` 到 `now_ms` 经过的整周期数；时钟回拨按零计。
pub fn cycles_elapsed(started_ms: u64, now_ms: u64) -> u32 {
    u32::try_from(now_ms.saturating_sub(started_ms) / APIARY_WOOD_CYCLE_MS).unwrap_or(u32::MAX)
}

/// 蜂箱累计产出：返回（蜂巢件数，蜂胶件数）；`percent` 为工效百分数（100 即基准）。
pub fn comb_yield(
    b: Breed,
    cycles: u32,
    percent: u32,
    combs: &mut Accum,
    propolis: &mut Accum,
) -> (u32, u32) {
    (
        combs.add(b.comb_milli(), percent, cycles),
        propolis.add(b.propolis_milli(), percent, cycles),
    )
}

/// 野生蜂巢按区域气候取原野或林荫：离品种中心档（温度差加湿度差）更近者，相等取原野。
pub fn wild_hive_breed(c: Climate) -> Breed {
    let dist = |b: Breed| {
        let m = b.center();
        c.temp.abs_diff(m.temp) + c.humid.abs_diff(m.humid)
    };
    if dist(Breed::Shade) < dist(Breed::Field) {
        Breed::Shade
    } else {
        Breed::Field
    }
}

/// 采集野生蜂巢得到的（母蜂数，雄蜂数）：1 只母蜂和 `drones` 只雄蜂。
pub fn wild_hive_harvest(drones: u8) -> (u8, u8) {
    (1, drones)
}

/// 鉴定失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentifyError {
    /// 基因位不存在。
    NoLocus,
    /// 该基因位已鉴定过，不再消耗蜂蜜。
    Known,
    /// 蜂蜜不足 1/4 份。
    NoHoney,
}

/// 鉴定台：消耗 1/4 份蜂蜜，把指定基因位永久记在个体上；返回剩余蜂蜜（1/4 份）。
pub fn identify_at_bench(
    g: &mut Genome,
    locus: usize,
    honey_quarters: u32,
) -> Result<u32, IdentifyError> {
    if locus >= g.genes.len() || locus >= 32 {
        return Err(IdentifyError::NoLocus);
    }
    if g.is_identified(locus) {
        return Err(IdentifyError::Known);
    }
    let left = honey_quarters
        .checked_sub(IDENTIFY_HONEY_QUARTERS)
        .ok_or(IdentifyError::NoHoney)?;
    g.identify(locus);
    Ok(left)
}

/// 气候罩：整体平移范围内的温度带或湿度带一档，越界夹在带内。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hood {
    /// 升温罩。
    TempUp,
    /// 降温罩。
    TempDown,
    /// 增湿罩。
    HumidUp,
    /// 减湿罩。
    HumidDown,
}

impl Hood {
    /// 对范围内气候施加该罩的调节。
    pub fn apply(self, c: Climate) -> Climate {
        match self {
            Self::TempUp => c.shifted(1, 0),
            Self::TempDown => c.shifted(-1, 0),
            Self::HumidUp => c.shifted(0, 1),
            Self::HumidDown => c.shifted(0, -1),
        }
    }
}

/// 农区尺寸不合规。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FarmSize {
    /// 越界的边长。
    pub side: u8,
}

/// 农场管理器与边框围出的矩形农区：两边长都须在 5 至 15 格；返回格数。
pub fn farm_area(w: u8, h: u8) -> Result<u32, FarmSize> {
    for side in [w, h] {
        if !(FARM_SIDE_MIN..=FARM_SIDE_MAX).contains(&side) {
            return Err(FarmSize { side });
        }
    }
    Ok(u32::from(w) * u32::from(h))
}
