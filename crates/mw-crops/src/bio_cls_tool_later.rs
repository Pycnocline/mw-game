//! 后期手持工具：蜂巢定位器、土壤探针、嫁接刀、洒水壶、取巢勺与手提篮。
//!
//! 时间只取调用方给的游戏毫秒；距离用整数平方比较，概率以万分点表示，
//! 全部为整数运算，同样输入得到同样结果。

use crate::Block;
use mw_coord::Coord;

/// 蜂巢定位器的搜索半径，格。
pub const LOCATOR_RANGE: i64 = 128;
/// 找不到野生蜂巢时的提示。
pub const LOCATOR_NONE_MSG: &str = "范围内没有";
/// 嫁接刀对未授粉树叶给原生木树苗的概率，万分点（5%）。
pub const GRAFT_NATIVE_BP: u16 = 500;
/// 洒水壶让农田按湿润计的时长，10 分钟。
pub const WATER_CAN_MOIST_MS: u64 = 600_000;
/// 取巢勺采后野生蜂巢可再采的等待时间，15 分钟。
pub const SCOOP_REGEN_MS: u64 = 900_000;
/// 手提篮的格数。
pub const BASKET_SLOTS: usize = 12;

/// 一处野生蜂巢：位置与蜂种。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WildHive<'a> {
    /// 方块坐标 (x, y, z)。
    pub pos: [Coord; 3],
    /// 蜂种的标识。
    pub breed: &'a str,
}

/// 定位器的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locate {
    /// 找到：蜂巢在输入表中的序号与距离平方。
    Found {
        /// 序号。
        index: usize,
        /// 距离平方，格²。
        dist_sq: i64,
    },
    /// 范围内没有，提示见 [`LOCATOR_NONE_MSG`]。
    NoneInRange,
    /// 过滤的蜂种还没有鉴定过。
    NotIdentified,
}

/// 指向 128 格内最近的野生蜂巢；`filter` 只能选已鉴定过的蜂种。距离相等取序号小者。
pub fn locate_hive(
    from: [Coord; 3],
    hives: &[WildHive],
    filter: Option<&str>,
    identified: &[&str],
) -> Locate {
    if filter.is_some_and(|f| !identified.contains(&f)) {
        return Locate::NotIdentified;
    }
    let limit = LOCATOR_RANGE * LOCATOR_RANGE;
    let mut best: Option<(usize, i64)> = None;
    for (index, h) in hives.iter().enumerate() {
        if filter.is_some_and(|f| f != h.breed) {
            continue;
        }
        let d: i64 = (0..3)
            .map(|k| (i64::from(h.pos[k]) - i64::from(from[k])).pow(2))
            .sum();
        if d <= limit && best.is_none_or(|(_, b)| d < b) {
            best = Some((index, d));
        }
    }
    best.map_or(Locate::NoneInRange, |(index, dist_sq)| Locate::Found {
        index,
        dist_sq,
    })
}

/// 土壤探针停工原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StallCause {
    /// 缺基质。
    Substrate,
    /// 气候不合。
    Climate,
    /// 不湿润。
    Dry,
    /// 养分不足，需要与已有。
    Nutrient {
        /// 每阶段所需。
        need: u32,
        /// 库存。
        have: u32,
    },
    /// 光照不足。
    Dark,
}

/// 探针读数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeReading {
    /// 养分库存。
    pub nutrient: u32,
    /// 是否湿润。
    pub moist: bool,
    /// 基质方块标识；农田为空。
    pub substrate: Option<String>,
    /// 所在格光照等级。
    pub light: u8,
    /// 停工原因；没有停工为空。
    pub stalled: Option<StallCause>,
}

/// 点选农田或种植槽得到的读数；`blocked` 取自作物的停工状态。
pub fn probe(
    nutrient: u32,
    moist: bool,
    substrate: Option<&str>,
    light: u8,
    blocked: Option<&Block>,
) -> ProbeReading {
    let stalled = blocked.map(|b| match b {
        Block::Substrate(_) => StallCause::Substrate,
        Block::Climate(_) => StallCause::Climate,
        Block::Dry => StallCause::Dry,
        Block::Nutrient { need, have } => StallCause::Nutrient {
            need: *need,
            have: *have,
        },
        Block::Dark => StallCause::Dark,
    });
    ProbeReading {
        nutrient,
        moist,
        substrate: substrate.map(str::to_owned),
        light,
        stalled,
    }
}

/// 嫁接刀的掉落。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraftDrop {
    /// 混合树苗。
    Mixed,
    /// 原生木树苗。
    Native,
    /// 无掉落。
    Nothing,
}

/// 嫁接结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Graft {
    /// 掉落物。
    pub drop: GraftDrop,
    /// 树叶是否保留；登记册只写了授粉树叶保留，未授粉时为空。
    pub leaves_kept: Option<bool>,
}

/// 对树叶使用嫁接刀：授粉的必定掉混合树苗且树叶保留；未授粉的 `roll`（0 至 9,999）小于 500 给原生木树苗。
pub fn graft(pollinated: bool, roll: u16) -> Graft {
    if pollinated {
        return Graft {
            drop: GraftDrop::Mixed,
            leaves_kept: Some(true),
        };
    }
    let drop = if roll < GRAFT_NATIVE_BP {
        GraftDrop::Native
    } else {
        GraftDrop::Nothing
    };
    Graft {
        drop,
        leaves_kept: None,
    }
}

/// 洒水壶浇灌：以点选方块为中心、同层 3×3 范围内的农田，返回（农田序号，湿润到期毫秒）。
pub fn water_area(center: [Coord; 3], farmland: &[[Coord; 3]], now_ms: u64) -> Vec<(usize, u64)> {
    farmland
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p[1] == center[1] && (p[0] - center[0]).abs() <= 1 && (p[2] - center[2]).abs() <= 1
        })
        .map(|(i, _)| (i, now_ms.saturating_add(WATER_CAN_MOIST_MS)))
        .collect()
}

/// 农田此刻是否按湿润计：水源或降水湿润，或洒水壶的湿润未到期。
pub fn moist_with_can(natural_moist: bool, can_until_ms: Option<u64>, now_ms: u64) -> bool {
    natural_moist || can_until_ms.is_some_and(|t| now_ms < t)
}

/// 野生蜂巢被取巢勺采集后的再采计时。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScoopSpot {
    /// 上次采集的游戏毫秒；从未采过为空。
    pub last_ms: Option<u64>,
}

impl ScoopSpot {
    /// 采集：返回（母蜂数，雄蜂数），巢保留；未满 15 分钟返回剩余毫秒。
    pub fn scoop(&mut self, now_ms: u64, drones: u8) -> Result<(u8, u8), u64> {
        let left = self.remaining_ms(now_ms);
        if left > 0 {
            return Err(left);
        }
        self.last_ms = Some(now_ms);
        Ok(mw_genome::bio_breeding_genome::wild_hive_harvest(drones))
    }
    /// 距离可再采还剩的毫秒。
    pub fn remaining_ms(&self, now_ms: u64) -> u64 {
        self.last_ms.map_or(0, |t| {
            (t.saturating_add(SCOOP_REGEN_MS)).saturating_sub(now_ms)
        })
    }
}

/// 手提篮能装的物品类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemClass {
    /// 种子。
    Seed,
    /// 食材。
    Ingredient,
    /// 饲料。
    Feed,
    /// 其他。
    Other,
}

/// 手提篮：12 格，只装种子、食材与饲料。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Basket {
    slots: Vec<(String, u32)>,
}

impl Basket {
    /// 空篮。
    pub fn new() -> Self {
        Self::default()
    }
    /// 已占用的格数。
    pub fn used_slots(&self) -> usize {
        self.slots.len()
    }
    /// 某物品的总数。
    pub fn count(&self, item: &str) -> u32 {
        self.slots
            .iter()
            .filter(|(i, _)| i == item)
            .map(|(_, n)| n)
            .sum()
    }
    /// 放入物品：先补同种未满的格，再占新格；返回放不下的数量。非种子、食材、饲料原样退回。
    pub fn insert(&mut self, item: &str, class: ItemClass, mut qty: u32, stack_max: u32) -> u32 {
        if class == ItemClass::Other || stack_max == 0 {
            return qty;
        }
        for slot in self.slots.iter_mut().filter(|s| s.0 == item) {
            let add = qty.min(stack_max.saturating_sub(slot.1));
            slot.1 += add;
            qty -= add;
        }
        while qty > 0 && self.slots.len() < BASKET_SLOTS {
            let add = qty.min(stack_max);
            self.slots.push((item.to_owned(), add));
            qty -= add;
        }
        qty
    }
}
