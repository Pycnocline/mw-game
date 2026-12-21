//! 恒星外观预设的解锁规则（#636，首版之后）。
//!
//! 八个预设纯外观：不耗燃料、不影响任何数值。除“默认”外，每个由一次首次事件解锁，
//! 解锁后永久保留。[`Tracker`] 每帧观察核心与熔炉的公开状态，只记事实，不改它们。
//! 数据（颜色描述与解锁条件）在分片 `endgame-cls-preset-later`。

use crate::star_core::{Core, Perks};
use crate::star_forge::{Bay, Forge};

/// 累计星痕达到多少点解锁“紫晕”。
pub const VIOLET_POINTS: u64 = 10;
/// 燃烧档首次达到多少解锁“蔚蓝”。
pub const AZURE_LEVEL: u8 = 3;
/// 三环全部建成时的环数。
pub const ALL_RINGS: u8 = 3;

/// 恒星外观预设。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// 默认，白金色，出厂可用。
    Default,
    /// 七彩，首批高温冶炼完成解锁。
    Rainbow,
    /// 余烬，首次点火解锁。
    Ember,
    /// 蔚蓝，燃烧档首次达到 3 解锁。
    Azure,
    /// 翠绿，首次产出等离子流解锁。
    Verdant,
    /// 紫晕，累计得到 10 点星痕解锁。
    Violet,
    /// 灰烬，熄火一次后解锁。
    Mono,
    /// 暮光，三环全部建成解锁。
    Dusk,
}

impl Look {
    /// 八个预设，顺序与登记册一致。
    pub const ALL: [Look; 8] = [
        Look::Default,
        Look::Rainbow,
        Look::Ember,
        Look::Azure,
        Look::Verdant,
        Look::Violet,
        Look::Mono,
        Look::Dusk,
    ];

    /// 登记 id。
    pub fn item_id(self) -> &'static str {
        match self {
            Look::Default => "base:star_forge_look_default",
            Look::Rainbow => "base:star_forge_look_rainbow",
            Look::Ember => "base:star_forge_look_ember",
            Look::Azure => "base:star_forge_look_azure",
            Look::Verdant => "base:star_forge_look_verdant",
            Look::Violet => "base:star_forge_look_violet",
            Look::Mono => "base:star_forge_look_mono",
            Look::Dusk => "base:star_forge_look_dusk",
        }
    }
}

/// 可存档的解锁事实。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Saved {
    /// 核心点着过。
    pub ignited: bool,
    /// 到过的最高燃烧档。
    pub max_level: u8,
    /// 熔炼舱完成过批次。
    pub hot_batch: bool,
    /// 等离子舱完成过批次。
    pub plasma: bool,
    /// 熄火次数。
    pub shutdowns: u32,
    /// 累计得到的星痕点。
    pub points: u64,
    /// 已建成的环数。
    pub rings: u8,
    /// 上一次观察时核心是否点着。
    pub was_lit: bool,
}

/// 观察核心与熔炉，记录解锁条件是否已满足。
#[derive(Clone, Debug, Default)]
pub struct Tracker {
    s: Saved,
}

impl Tracker {
    /// 观察核心：点火、燃烧档、熄火与累计星痕。每次推进后调用。
    pub fn observe_core(&mut self, core: &Core, perks: &Perks) {
        if core.lit() {
            self.s.ignited = true;
            self.s.max_level = self.s.max_level.max(core.level());
        } else if self.s.was_lit {
            self.s.shutdowns += 1;
        }
        self.s.was_lit = core.lit();
        self.s.points = self.s.points.max(core.points_earned(perks));
    }

    /// 观察熔炉各舱的订单：熔炼舱或等离子舱有完成的批次。
    /// 订单被新订单替换前要调用，否则已完成的批数会被丢掉。
    pub fn observe_forge(&mut self, forge: &Forge) {
        for c in &forge.chambers {
            let done = c.order.as_ref().is_some_and(|o| o.done > 0);
            match c.bay {
                Bay::Smelt if done => self.s.hot_batch = true,
                Bay::Plasma if done => self.s.plasma = true,
                _ => {}
            }
        }
    }

    /// 告知已建成的环数，只增不减。
    pub fn set_rings_built(&mut self, n: u8) {
        self.s.rings = self.s.rings.max(n);
    }

    /// 某预设是否已解锁。
    pub fn unlocked(&self, look: Look) -> bool {
        match look {
            Look::Default => true,
            Look::Rainbow => self.s.hot_batch,
            Look::Ember => self.s.ignited,
            Look::Azure => self.s.max_level >= AZURE_LEVEL,
            Look::Verdant => self.s.plasma,
            Look::Violet => self.s.points >= VIOLET_POINTS,
            Look::Mono => self.s.shutdowns >= 1,
            Look::Dusk => self.s.rings >= ALL_RINGS,
        }
    }

    /// 已解锁的预设，按登记顺序。
    pub fn unlocked_looks(&self) -> Vec<Look> {
        Look::ALL
            .into_iter()
            .filter(|&l| self.unlocked(l))
            .collect()
    }

    /// 存档。
    pub fn save(&self) -> Saved {
        self.s
    }

    /// 读档。
    pub fn load(&mut self, s: Saved) {
        self.s = s;
    }
}

/// 选择了未解锁的预设。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Locked(pub Look);

/// 外观台：当前预设，换预设立即生效，只改外观。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Console {
    current: Look,
}

impl Default for Console {
    fn default() -> Self {
        Self {
            current: Look::Default,
        }
    }
}

impl Console {
    /// 当前预设。
    pub fn current(&self) -> Look {
        self.current
    }

    /// 换预设，未解锁时拒绝且不变。
    pub fn select(&mut self, look: Look, tracker: &Tracker) -> Result<(), Locked> {
        if !tracker.unlocked(look) {
            return Err(Locked(look));
        }
        self.current = look;
        Ok(())
    }
}
