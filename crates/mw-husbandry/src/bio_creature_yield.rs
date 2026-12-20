//! 生物产出：乳畜、绒畜、羽禽的周期与饲料，围栏容量，野生家畜入栏，生物模拟舱与档案的规则。
//!
//! 时间只取调用方给的游戏毫秒；份量以微份计（1 份 = 120 微份），产物以千分件计，全部为整数运算。

#![deny(missing_docs)]

use crate::{AnimalDef, Archive, Drop, Pen, PenErr, PodDef};

/// 一份饲料或培养基的微份数。
pub const PORTION_MICRO: u32 = 120;
/// 围栏内每只成年个体占用的地面格数。
pub const CELLS_PER_ADULT: u32 = 4;
/// 乳畜的周期，毫秒。
pub const DAIRY_CYCLE_MS: u64 = 300_000;
/// 绒畜的周期，毫秒。
pub const FLEECE_CYCLE_MS: u64 = 600_000;
/// 羽禽的周期，毫秒。
pub const FOWL_CYCLE_MS: u64 = 240_000;
/// 生物模拟舱的周期，毫秒。
pub const POD_CYCLE_MS: u64 = 30_000;
/// 生物模拟舱的功率，每秒。
pub const POD_POWER_PER_S: u32 = 128;
/// 生物模拟舱每周期消耗的培养基，微份（1/4 份）。
pub const POD_MEDIUM_MICRO: u32 = PORTION_MICRO / 4;

/// 三种圈养家畜。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Livestock {
    /// 乳畜，产鲜奶。
    Dairy,
    /// 绒畜，产绒毛。
    Fleece,
    /// 羽禽，产鸡蛋。
    Fowl,
}

impl Livestock {
    /// 实体类型的标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Dairy => "base:animal_dairy",
            Self::Fleece => "base:animal_fleece",
            Self::Fowl => "base:animal_fowl",
        }
    }
    /// 对应野生家畜的标识；圈入饲养栏后成为该种成年个体。
    pub fn wild_id(self) -> &'static str {
        match self {
            Self::Dairy => "base:wild_herd_dairy",
            Self::Fleece => "base:wild_herd_fleece",
            Self::Fowl => "base:wild_herd_fowl",
        }
    }
    /// 周期，毫秒：乳畜 5 分钟、绒畜 10 分钟、羽禽 4 分钟。
    pub fn cycle_ms(self) -> u64 {
        match self {
            Self::Dairy => DAIRY_CYCLE_MS,
            Self::Fleece => FLEECE_CYCLE_MS,
            Self::Fowl => FOWL_CYCLE_MS,
        }
    }
    /// 每周期的饲料：乳畜与绒畜吃 1 份草料，羽禽吃 1/4 份谷物（谷物以类名 `grain` 记）。
    pub fn feed(self) -> (&'static str, u32) {
        match self {
            Self::Dairy | Self::Fleece => ("base:fodder", PORTION_MICRO),
            Self::Fowl => ("grain", PORTION_MICRO / 4),
        }
    }
    /// 每周期的产物与千分件：鲜奶 1,000、绒毛 2,000、鸡蛋 1,000。
    pub fn product(self) -> (&'static str, u32) {
        match self {
            Self::Dairy => ("base:milk", 1_000),
            Self::Fleece => ("base:fleece", 2_000),
            Self::Fowl => ("base:egg", 1_000),
        }
    }
    /// 生成饲养栏用的动物定义；怀胎与幼年时长登记册未给，由调用方传入。
    pub fn def(self, gestation_ms: u64, juvenile_ms: u64) -> AnimalDef {
        let (feed_item, feed_micro) = self.feed();
        let (item, milli) = self.product();
        AnimalDef {
            id: self.id().into(),
            cycle_ms: self.cycle_ms(),
            feed_item: feed_item.into(),
            feed_micro,
            products: vec![(item.into(), milli)],
            gestation_ms,
            juvenile_ms,
            cull: vec![],
        }
    }
}

/// 围栏围出的地面格数能容纳的成年个体数：每 4 格 1 只，向下取整。
pub fn fence_capacity(cells: u32) -> u32 {
    cells / CELLS_PER_ADULT
}

/// 把野生家畜圈入饲养栏：成为该种成年个体，栏满则拒绝。`species` 是 `defs` 里的下标。
pub fn pen_wild_herd(pen: &mut Pen, species: u16, now_ms: u64) -> Result<(), PenErr> {
    pen.add_adult(species, now_ms)
}

/// 生物模拟舱的定义：30 秒周期，功率每秒 128，每周期 1/4 份培养基。
pub fn sim_pod_def() -> PodDef {
    PodDef {
        cycle_ms: POD_CYCLE_MS,
        power_w: POD_POWER_PER_S,
        medium_item: "base:culture_medium".into(),
        medium_micro: POD_MEDIUM_MICRO,
    }
}

/// 采样针取得的生物档案：只记录种类，掉落表写在数据里。
pub fn sampled_archive(kind: &str, drops: Vec<Drop>) -> Archive {
    Archive {
        id: kind.into(),
        drops,
    }
}
