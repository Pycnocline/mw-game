//! 奖杯种类、触发事件与发放簿。

use std::collections::{BTreeMap, BTreeSet};

/// 奖杯不提供属性：恒为假，接线侧不得据此加属性。
pub const TROPHY_GRANTS_STATS: bool = false;

/// 需要开局报名的挑战。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Challenge {
    /// 不用区域建造器。
    NoAreaBuilder,
    /// 低能耗。
    LowEnergy,
}

/// 奖杯物品的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trophy {
    /// 电钻满级。
    DrillMax,
    /// 首次悬停。
    FirstHover,
    /// 护盾挡下重击。
    ShieldBlock,
    /// 首座大型结构。
    FirstStructure,
    /// 首次达到某级能级（1 到 6）。
    Tier(u8),
    /// 订单产量纪录。
    OutputRecord,
    /// 挑战奖杯。
    Challenge(Challenge),
    /// 首次击败精英。
    FirstElite,
    /// 首次破解宝库。
    FirstVault,
    /// 首次复现蓝图。
    FirstBlueprint,
}

impl Trophy {
    /// 全部 16 种奖杯，按登记顺序。
    pub fn all() -> Vec<Trophy> {
        let mut v = vec![
            Self::DrillMax,
            Self::FirstHover,
            Self::ShieldBlock,
            Self::FirstStructure,
        ];
        v.extend((1..=6).map(Self::Tier));
        v.extend([
            Self::OutputRecord,
            Self::Challenge(Challenge::NoAreaBuilder),
            Self::Challenge(Challenge::LowEnergy),
            Self::FirstElite,
            Self::FirstVault,
            Self::FirstBlueprint,
        ]);
        v
    }

    /// 登记 id；能级超出 1 到 6 没有对应物品，返回 `None`。
    pub fn id(self) -> Option<&'static str> {
        Some(match self {
            Self::DrillMax => "base:trophy_drill_max",
            Self::FirstHover => "base:trophy_first_hover",
            Self::ShieldBlock => "base:trophy_shield_block",
            Self::FirstStructure => "base:trophy_first_structure",
            Self::Tier(1) => "base:trophy_tier_t1",
            Self::Tier(2) => "base:trophy_tier_t2",
            Self::Tier(3) => "base:trophy_tier_t3",
            Self::Tier(4) => "base:trophy_tier_t4",
            Self::Tier(5) => "base:trophy_tier_t5",
            Self::Tier(6) => "base:trophy_tier_t6",
            Self::Tier(_) => return None,
            Self::OutputRecord => "base:trophy_output_record",
            Self::Challenge(Challenge::NoAreaBuilder) => "base:trophy_challenge_no_area_builder",
            Self::Challenge(Challenge::LowEnergy) => "base:trophy_challenge_low_energy",
            Self::FirstElite => "base:trophy_first_elite",
            Self::FirstVault => "base:trophy_first_vault",
            Self::FirstBlueprint => "base:trophy_first_blueprint",
        })
    }

    /// 由登记 id 取奖杯。
    pub fn from_id(id: &str) -> Option<Trophy> {
        Self::all().into_iter().find(|t| t.id() == Some(id))
    }
}

/// 触发奖杯的游戏事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// 电钻升级到 `level`，满级为 `max`。
    DrillLevel {
        /// 当前等级。
        level: u32,
        /// 最高等级。
        max: u32,
    },
    /// 推进背带悬停到 `height`，限定高度为 `limit`。
    Hover {
        /// 悬停高度。
        height: i32,
        /// 限定高度。
        limit: i32,
    },
    /// 护盾胸甲挡下一次攻击；只有重击算数。
    ShieldBlock {
        /// 是否为重击。
        heavy: bool,
    },
    /// 建成一座大型结构。
    StructureBuilt,
    /// 达到某级能级。
    TierReached(u8),
    /// 一张订单的产量；严格超过 `line` 才算纪录。
    OrderOutput {
        /// 订单产量。
        output: u64,
        /// 纪录线。
        line: u64,
    },
    /// 击败一只精英。
    EliteDefeated,
    /// 开启宝库奖励台。
    VaultOpened,
    /// 按蓝图投影完成整座结构。
    BlueprintDone,
    /// 完成某个挑战。
    ChallengeDone(Challenge),
}

/// 一次发放记录：谁、在哪个游戏日拿到。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Award {
    /// 奖杯种类。
    pub trophy: Trophy,
    /// 获得者。
    pub owner: String,
    /// 获得时的游戏刻。
    pub tick: u64,
    /// 获得时的游戏日，从 0 数起。
    pub day: u64,
}

/// 奖杯发放簿：每种奖杯只发放一次（首次达成）。
#[derive(Clone, Debug)]
pub struct TrophyBook {
    awards: BTreeMap<Trophy, Award>,
    enrolled: BTreeSet<Challenge>,
    failed: BTreeSet<Challenge>,
    ticks_per_day: u64,
}

impl TrophyBook {
    /// 新建；`ticks_per_day` 为每个游戏日的刻数，0 按 1 处理。
    pub fn new(ticks_per_day: u64) -> Self {
        Self {
            awards: BTreeMap::new(),
            enrolled: BTreeSet::new(),
            failed: BTreeSet::new(),
            ticks_per_day: ticks_per_day.max(1),
        }
    }

    /// 是否已拿到某奖杯。
    pub fn has(&self, t: Trophy) -> bool {
        self.awards.contains_key(&t)
    }

    /// 某奖杯的发放记录。
    pub fn award(&self, t: Trophy) -> Option<&Award> {
        self.awards.get(&t)
    }

    /// 开局报名挑战；只有开局阶段（`at_start`）能报，已报过返回假。
    pub fn enroll(&mut self, c: Challenge, at_start: bool) -> bool {
        at_start && self.enrolled.insert(c)
    }

    /// 违反挑战条件（用了区域建造器、超出能耗），此后不再能拿该挑战奖杯。
    pub fn violate(&mut self, c: Challenge) {
        self.failed.insert(c);
    }

    /// 处理一个事件；条件满足且首次达成时发放并返回记录。
    pub fn on_event(&mut self, e: Event, owner: &str, tick: u64) -> Option<Award> {
        let trophy = match e {
            Event::DrillLevel { level, max } if level >= max => Trophy::DrillMax,
            Event::Hover { height, limit } if height >= limit => Trophy::FirstHover,
            Event::ShieldBlock { heavy: true } => Trophy::ShieldBlock,
            Event::StructureBuilt => Trophy::FirstStructure,
            Event::TierReached(t) if (1..=6).contains(&t) => Trophy::Tier(t),
            Event::OrderOutput { output, line } if output > line => Trophy::OutputRecord,
            Event::EliteDefeated => Trophy::FirstElite,
            Event::VaultOpened => Trophy::FirstVault,
            Event::BlueprintDone => Trophy::FirstBlueprint,
            Event::ChallengeDone(c) if self.enrolled.contains(&c) && !self.failed.contains(&c) => {
                Trophy::Challenge(c)
            }
            _ => return None,
        };
        if self.has(trophy) {
            return None;
        }
        let a = Award {
            trophy,
            owner: owner.to_owned(),
            tick,
            day: tick / self.ticks_per_day,
        };
        self.awards.insert(trophy, a.clone());
        Some(a)
    }
}
