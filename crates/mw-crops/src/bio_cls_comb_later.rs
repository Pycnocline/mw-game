//! 后期蜂巢：十七种功能蜂种的蜂巢产出、气候中心、突变来源与离心产物。
//!
//! 份量以 1/4 份为单位，概率以万分点表示，产出以千分件累计；全部为整数运算，
//! 只依赖调用方给的游戏时间与场地状态，同样输入得到同样结果。

use mw_genome::Climate;

/// 突变的近旁方块检查半径（格）。
pub const NEARBY_RADIUS: u8 = 4;

/// 显隐性。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dominance {
    /// 显性。
    Dominant,
    /// 隐性。
    Recessive,
}

/// 蜂种来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// 野外得到，不靠突变；值为野生蜂巢的说明名。
    Wild(&'static str),
    /// 由两个亲本突变得到。
    Mutation {
        /// 亲本甲：蜂种产物蜂巢的标识，或基础蜂种名（原野、林荫、花蜜）。
        a: &'static str,
        /// 亲本乙，写法同甲。
        b: &'static str,
        /// 突变概率，万分点。
        chance_bp: u16,
    },
}

/// 突变的附加条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    /// 湿度带不低于给定档。
    HumidAtLeast(u8),
    /// 近旁 4 格内有指定方块。
    Near(&'static str),
    /// 蜂箱接入的储罐内有指定流体 1 份，突变时消耗。
    TankHas(&'static str),
}

/// 一种蜂种的蜂巢定义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombSpecies {
    /// 蜂巢的物品标识。
    pub id: &'static str,
    /// 显隐性。
    pub dominance: Dominance,
    /// 品种气候中心：温度 0 寒至 4 炽，湿度 0 干至 2 湿。
    pub center: Climate,
    /// 每周期蜂巢基础产出，千分件。
    pub comb_milli: u32,
    /// 每周期蜂胶基础产出，千分件；无则为 0。
    pub propolis_milli: u32,
    /// 来源。
    pub origin: Origin,
    /// 突变附加条件，全部成立才可突变。
    pub conds: &'static [Cond],
    /// 离心产物，`(物品, 1/4 份数)`；一次离心消耗 1 个蜂巢。
    pub spin: &'static [(&'static str, u32)],
}

mod table;
pub use table::COMB_TABLE;

/// 按蜂巢标识查蜂种。
pub fn species(id: &str) -> Option<&'static CombSpecies> {
    COMB_TABLE.iter().find(|s| s.id == id)
}

/// 突变发生处的场地状态。
#[derive(Clone, Copy, Debug, Default)]
pub struct Site<'a> {
    /// 蜂箱处的湿度带。
    pub humid: u8,
    /// 近旁 4 格内出现的方块标识。
    pub nearby: &'a [&'a str],
    /// 蜂箱接入的储罐内乙醇，单位 1/4 份。
    pub ethanol_quarters: u32,
}

impl CombSpecies {
    /// 野外得到、不靠突变的蜂种。
    pub fn is_wild(&self) -> bool {
        matches!(self.origin, Origin::Wild(_))
    }
    /// 场地是否满足全部附加条件；乙醇需有 1 份（4 个 1/4 份）。
    pub fn conds_met(&self, site: &Site) -> bool {
        self.conds.iter().all(|c| match *c {
            Cond::HumidAtLeast(h) => site.humid >= h,
            Cond::Near(b) => site.nearby.contains(&b),
            Cond::TankHas(_) => site.ethanol_quarters >= 4,
        })
    }
    /// 离心 `n` 个蜂巢得到的产物，`(物品, 1/4 份数)`。
    pub fn centrifuge(&self, n: u32) -> Vec<(&'static str, u32)> {
        self.spin.iter().map(|&(i, q)| (i, q * n)).collect()
    }
}

/// 两个亲本按表序可突变出的蜂种：亲本组合不分先后，附加条件须成立。
pub fn candidates(a: &str, b: &str, site: &Site) -> Vec<&'static CombSpecies> {
    COMB_TABLE
        .iter()
        .filter(|s| match s.origin {
            Origin::Mutation { a: x, b: y, .. } => {
                ((x, y) == (a, b) || (x, y) == (b, a)) && s.conds_met(site)
            }
            Origin::Wild(_) => false,
        })
        .collect()
}

/// 突变成功后酒蜂消耗乙醇 1 份（4 个 1/4 份），返回剩余；其他蜂种原样返回。
pub fn settle_mutation(s: &CombSpecies, ethanol_quarters: u32) -> u32 {
    if s.conds.iter().any(|c| matches!(c, Cond::TankHas(_))) {
        ethanol_quarters.saturating_sub(4)
    } else {
        ethanol_quarters
    }
}
