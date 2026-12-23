//! 地面陷阱、路障、炮台护墙与警报器。

use super::{Creature, Kind};
use mw_coord::Coord;

/// 捕兽夹单次伤害。
pub const SNARE_DAMAGE: u32 = 4;
/// 捕兽夹定身时长（毫秒）。
pub const SNARE_ROOT_MS: u64 = 3000;
/// 警报器范围（格）。
pub const SIREN_RANGE: u32 = 32;
/// 尖桩每次踩踏的伤害（待平衡：设计未给数值）。
pub const SPIKE_DAMAGE: u32 = 2;
/// 尖桩的减速百分比（待平衡）。
pub const SPIKE_SLOW_PERCENT: u32 = 40;
/// 尖桩减速持续时长，毫秒（待平衡）。
pub const SPIKE_SLOW_MS: u64 = 2000;
/// 路障满耐久（待平衡）。
pub const BARRICADE_HP: u32 = 40;
/// 炮台护墙满耐久（待平衡）。
pub const WALL_HP: u32 = 60;

/// 陷阱触发的效果；数值由陷阱自带，调用方负责结算。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrapHit {
    /// 伤害。
    pub damage: u32,
    /// 定身毫秒数，0 表示不定身。
    pub root_ms: u64,
    /// 减速百分比，0 表示不减速。
    pub slow_percent: u32,
}

/// 捕兽夹：触发一次后需用扳手重新张开。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnareTrap {
    armed: bool,
}

impl Default for SnareTrap {
    fn default() -> Self {
        Self { armed: true }
    }
}

impl SnareTrap {
    /// 是否张开。
    pub fn armed(&self) -> bool {
        self.armed
    }
    /// 生物踩上：仅张开时对敌对生物生效，之后合拢。
    pub fn step_on(&mut self, kind: Kind) -> Option<TrapHit> {
        if !self.armed || !kind.is_hostile() {
            return None;
        }
        self.armed = false;
        Some(TrapHit {
            damage: SNARE_DAMAGE,
            root_ms: SNARE_ROOT_MS,
            slow_percent: 0,
        })
    }
    /// 扳手重新张开。
    pub fn rearm(&mut self) {
        self.armed = true;
    }
}

/// 尖桩：不会合拢，只伤害并减速敌对生物。伤害与减速未给出，由调用方按数据传入（待设计）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpikeStake {
    /// 每次踩踏的伤害。
    pub damage: u32,
    /// 减速百分比。
    pub slow_percent: u32,
}

impl SpikeStake {
    /// 规则常量给出的标准尖桩。
    pub const fn standard() -> Self {
        Self {
            damage: SPIKE_DAMAGE,
            slow_percent: SPIKE_SLOW_PERCENT,
        }
    }
    /// 生物踩上：敌对受伤并减速，玩家与中立不触发。
    pub fn step_on(&self, kind: Kind) -> Option<TrapHit> {
        kind.is_hostile().then_some(TrapHit {
            damage: self.damage,
            root_ms: 0,
            slow_percent: self.slow_percent,
        })
    }
}

/// 耐久构件：路障与炮台护墙共用，受损、可修复。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Durable {
    hp: u32,
    max_hp: u32,
}

impl Durable {
    /// 满耐久新建；耐久数值未给出，由调用方传入。
    pub fn new(max_hp: u32) -> Self {
        Self { hp: max_hp, max_hp }
    }
    /// 当前耐久。
    pub fn hp(&self) -> u32 {
        self.hp
    }
    /// 耐久上限。
    pub fn max_hp(&self) -> u32 {
        self.max_hp
    }
    /// 从存档的当前与上限耐久重建；当前值超过上限时夹到上限。
    pub fn from_parts(hp: u32, max_hp: u32) -> Self {
        Self {
            hp: hp.min(max_hp),
            max_hp,
        }
    }
    /// 是否仍立着（耐久大于 0）；路障立着才挡路。
    pub fn standing(&self) -> bool {
        self.hp > 0
    }
    /// 承受攻击，返回是否因此损毁。
    pub fn hit(&mut self, damage: u32) -> bool {
        let was = self.standing();
        self.hp = self.hp.saturating_sub(damage);
        was && !self.standing()
    }
    /// 修复，返回实际修回量；损毁后也可修。
    pub fn repair(&mut self, amount: u32) -> u32 {
        let added = amount.min(self.max_hp - self.hp);
        self.hp += added;
        added
    }
    /// 路障是否挡住敌对生物的路径；玩家与中立不被挡的规则未给出，只对敌对生效。
    pub fn blocks(&self, kind: Kind) -> bool {
        self.standing() && kind.is_hostile()
    }
}

/// 炮台护墙：墙立着时吸收对塔的攻击，返回传到塔上的伤害；倒下后才传（暂定）。
pub fn wall_absorb(wall: &mut Durable, damage: u32) -> u32 {
    if wall.standing() {
        wall.hit(damage);
        0
    } else {
        damage
    }
}

/// 警报器：收到信号发声与屏幕提示，不影响生物行为。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Siren {
    /// 是否收到信号。
    pub powered: bool,
}

impl Siren {
    /// 返回应收到屏幕提示的玩家编号（范围 32 格闭球内）；无信号时为空。
    pub fn alerted(&self, at: [Coord; 3], players: &[Creature]) -> Vec<u64> {
        if !self.powered {
            return Vec::new();
        }
        players
            .iter()
            .filter(|c| c.kind == Kind::Player && crate::within(c.pos, at, SIREN_RANGE).is_some())
            .map(|c| c.id)
            .collect()
    }
}
