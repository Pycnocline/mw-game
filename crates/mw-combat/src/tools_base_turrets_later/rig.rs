//! 守卫塔（一至三级）、改装件、供电扩展、目标名单与射程。

use super::{Creature, Kind};
use crate::Shot;
use mw_coord::Coord;

/// 守卫塔等级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TowerTier {
    /// 守卫塔：16 格、6 点、200 能量。
    T1,
    /// 二级：24 格、10 点、400 能量。
    T2,
    /// 三级：32 格、16 点、800 能量。
    T3,
}

/// 基础射击间隔（毫秒）；一级写明每秒 1 次，二、三级沿用（暂定）。
pub const BASE_INTERVAL_MS: u64 = 1000;
/// 供电扩展缺电时额外可发射的次数。
pub const EXPANDER_SHOTS: u32 = 20;
/// 每座塔最多装的改装件数。
pub const MAX_UPGRADES: usize = 2;

impl TowerTier {
    /// 基础数值：射程（格）、单次伤害、单次能量。
    pub fn stats(self) -> (u32, u32, u32) {
        match self {
            Self::T1 => (16, 6, 200),
            Self::T2 => (24, 10, 400),
            Self::T3 => (32, 16, 800),
        }
    }
}

/// 炮台改装件，每种占一槽。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upgrade {
    /// 射速 +25%。
    Rate,
    /// 射程 +8 格。
    Range,
    /// 耗能 −25%。
    Efficiency,
}

/// 装入改装件失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeError {
    /// 已装满 2 件。
    Full,
    /// 同种不叠加。
    Duplicate,
}

/// 目标名单：按类别勾选攻击对象，玩家与中立不可勾选。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetList {
    surface: bool,
    cave: bool,
    elite: bool,
}

impl Default for TargetList {
    fn default() -> Self {
        Self {
            surface: true,
            cave: true,
            elite: true,
        }
    }
}

impl TargetList {
    /// 勾选或取消一个类别；玩家与中立返回 false 且不改动。
    pub fn set(&mut self, kind: Kind, on: bool) -> bool {
        match kind {
            Kind::Surface => self.surface = on,
            Kind::Cave => self.cave = on,
            Kind::Elite => self.elite = on,
            Kind::Player | Kind::Neutral => return false,
        }
        true
    }
    /// 该类别是否会被攻击。
    pub fn allows(&self, kind: Kind) -> bool {
        match kind {
            Kind::Surface => self.surface,
            Kind::Cave => self.cave,
            Kind::Elite => self.elite,
            Kind::Player | Kind::Neutral => false,
        }
    }
}

/// 一座带改装、缓冲与目标名单的守卫塔。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tower {
    tier: TowerTier,
    upgrades: Vec<Upgrade>,
    expander: bool,
    reserve: u32,
    energy: u32,
    capacity: u32,
    cooldown_ms: u64,
    /// 目标名单，默认三类全勾。
    pub targets: TargetList,
}

impl Tower {
    /// 新建一座空电的塔。
    pub fn new(tier: TowerTier, capacity: u32) -> Self {
        Self {
            tier,
            upgrades: Vec::new(),
            expander: false,
            reserve: 0,
            energy: 0,
            capacity,
            cooldown_ms: 0,
            targets: TargetList::default(),
        }
    }
    /// 装入改装件。
    pub fn add_upgrade(&mut self, up: Upgrade) -> Result<(), UpgradeError> {
        if self.upgrades.contains(&up) {
            return Err(UpgradeError::Duplicate);
        }
        if self.upgrades.len() >= MAX_UPGRADES {
            return Err(UpgradeError::Full);
        }
        self.upgrades.push(up);
        Ok(())
    }
    /// 贴上供电扩展，缓冲立即充满 20 次。
    pub fn attach_expander(&mut self) {
        self.expander = true;
        self.reserve = EXPANDER_SHOTS;
    }
    /// 剩余缓冲发射次数。
    pub fn reserve(&self) -> u32 {
        self.reserve
    }
    /// 当前储能。
    pub fn energy(&self) -> u32 {
        self.energy
    }
    /// 有效射程（格）：基础加射程件的 8 格；放置时的射程投影取此值。
    pub fn range(&self) -> u32 {
        self.tier.stats().0 + 8 * u32::from(self.upgrades.contains(&Upgrade::Range))
    }
    /// 有效单次耗能：节能件按 75% 向下取整。
    pub fn shot_energy(&self) -> u32 {
        let base = self.tier.stats().2;
        if self.upgrades.contains(&Upgrade::Efficiency) {
            base * 75 / 100
        } else {
            base
        }
    }
    /// 有效射击间隔（毫秒）：射速件 +25% 即 1000×100/125。
    pub fn interval_ms(&self) -> u64 {
        if self.upgrades.contains(&Upgrade::Rate) {
            BASE_INTERVAL_MS * 100 / 125
        } else {
            BASE_INTERVAL_MS
        }
    }
    /// 充入能量，返回实际充入量；能量够一发时缓冲补满（暂定）。
    pub fn charge(&mut self, units: u32) -> u32 {
        let added = units.min(self.capacity - self.energy);
        self.energy += added;
        if self.expander && self.energy >= self.shot_energy() {
            self.reserve = EXPANDER_SHOTS;
        }
        added
    }
    /// 推进 `dt_ms`，只打名单内的敌对目标中最近者（同距取小编号）。
    /// 射击时刻是 [0, dt_ms) 内的偏移；电量不足先耗缓冲，缓冲发射不耗能量。
    pub fn tick(&mut self, dt_ms: u64, pos: [Coord; 3], seen: &[Creature]) -> Vec<Shot> {
        let mut shots = Vec::new();
        if dt_ms == 0 {
            return shots;
        }
        let range = self.range();
        let nearest = seen
            .iter()
            .filter(|c| c.kind.is_hostile() && self.targets.allows(c.kind))
            .filter_map(|c| Some((crate::within(c.pos, pos, range)?, c.id)))
            .min();
        let Some((_, target)) = nearest else {
            self.cooldown_ms = self.cooldown_ms.saturating_sub(dt_ms);
            return shots;
        };
        let (cost, damage, step) = (self.shot_energy(), self.tier.stats().1, self.interval_ms());
        let mut at_ms = self.cooldown_ms;
        while at_ms < dt_ms {
            let energy = if self.energy >= cost {
                self.energy -= cost;
                cost
            } else if self.reserve > 0 {
                self.reserve -= 1;
                0
            } else {
                break;
            };
            shots.push(Shot {
                target,
                damage,
                energy,
                at_ms,
            });
            at_ms += step;
        }
        self.cooldown_ms = at_ms.saturating_sub(dt_ms);
        shots
    }
}

impl Tower {
    /// 编码为存档字节：等级、改装件、扩展与缓冲、储能、冷却、目标名单。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![self.tier as u8, self.upgrades.len() as u8];
        b.extend(self.upgrades.iter().map(|&u| u as u8));
        b.push(u8::from(self.expander));
        for n in [self.reserve, self.energy, self.capacity] {
            b.extend(n.to_le_bytes());
        }
        b.extend(self.cooldown_ms.to_le_bytes());
        let t = self.targets;
        b.extend([t.surface, t.cave, t.elite].map(u8::from));
        b
    }
    /// 解码 [`Tower::encode`] 的字节，字段越界或有多余字节则报错。
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let (&tier, rest) = b.split_first().ok_or("炮台记录过短")?;
        let (&n, rest) = rest.split_first().ok_or("炮台记录过短")?;
        let n = usize::from(n);
        if n > MAX_UPGRADES || rest.len() != n + 1 + 12 + 8 + 3 {
            return Err("炮台记录长度无效".into());
        }
        let tier = match tier {
            0 => TowerTier::T1,
            1 => TowerTier::T2,
            2 => TowerTier::T3,
            _ => return Err("炮台等级无效".into()),
        };
        let mut upgrades = Vec::new();
        for &u in &rest[..n] {
            let up = match u {
                0 => Upgrade::Rate,
                1 => Upgrade::Range,
                2 => Upgrade::Efficiency,
                _ => return Err("改装件无效".into()),
            };
            if upgrades.contains(&up) {
                return Err("改装件重复".into());
            }
            upgrades.push(up);
        }
        let rest = &rest[n..];
        let flag = |x: u8| match x {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("炮台开关无效".to_string()),
        };
        let word = |i: usize| u32::from_le_bytes(rest[1 + i * 4..5 + i * 4].try_into().unwrap());
        let (reserve, energy, capacity) = (word(0), word(1), word(2));
        if energy > capacity || reserve > EXPANDER_SHOTS {
            return Err("炮台储能越界".into());
        }
        let cooldown_ms = u64::from_le_bytes(rest[13..21].try_into().unwrap());
        Ok(Self {
            tier,
            upgrades,
            expander: flag(rest[0])?,
            reserve,
            energy,
            capacity,
            cooldown_ms,
            targets: TargetList {
                surface: flag(rest[21])?,
                cave: flag(rest[22])?,
                elite: flag(rest[23])?,
            },
        })
    }
}
