//! 中立守护生物后期组：新手保护、三种守护生物与守护关系、鹿角换角。
//!
//! 全部为整数运算，只依赖调用方给出的游戏时间；同样输入得到同样结果。
//! 守护关系的转敌对判定沿用既有 [`crate::AngerBoard`]，本模块补登记表与提示。

use crate::GuardLink;

/// 新手保护时长：10 分钟，单位毫秒。
pub const SPAWN_PROTECTION_MS: u64 = 600_000;
/// 一次换角在地上留下的鹿角数：一对。
pub const ANTLERS_PER_SHED: u32 = 2;

/// 新进入世界的玩家的保护状态：保护期内敌对生物不主动盯上他。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnProtection {
    joined_ms: u64,
    struck: bool,
}

impl SpawnProtection {
    /// 玩家在 `joined_ms` 首次进入世界。
    pub fn new(joined_ms: u64) -> Self {
        Self {
            joined_ms,
            struck: false,
        }
    }

    /// 此刻保护是否生效：前 10 分钟内，且玩家还没打出第一击。
    pub fn active(&self, now_ms: u64) -> bool {
        !self.struck && now_ms.saturating_sub(self.joined_ms) < SPAWN_PROTECTION_MS
    }

    /// 玩家打出一击。保护期内的第一击提前结束保护；之后再调用无变化。
    pub fn on_player_strike(&mut self, now_ms: u64) {
        if self.active(now_ms) {
            self.struck = true;
        }
    }

    /// 敌对生物此刻能否主动盯上这名玩家。
    pub fn hostile_may_target(&self, now_ms: u64) -> bool {
        !self.active(now_ms)
    }

    /// 保护不改变伤害：受到与造成的伤害仍按原规则，即 100%。
    pub fn damage_percent(&self) -> u32 {
        100
    }
}

/// 三种守护生物，各守护一种特产方块。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Guard {
    /// 雪原驼鹿，守护霜苔丛。
    SnowElk,
    /// 晶甲虫，守护红晶簇。
    CrystalBeetle,
    /// 藤树懒，守护树脂藤。
    VineSloth,
}

impl Guard {
    /// 全部守护生物。
    pub const ALL: [Guard; 3] = [Guard::SnowElk, Guard::CrystalBeetle, Guard::VineSloth];

    /// 生物的全局标识。
    pub fn id(self) -> &'static str {
        match self {
            Guard::SnowElk => "base:fauna_snow_elk",
            Guard::CrystalBeetle => "base:fauna_crystal_beetle",
            Guard::VineSloth => "base:fauna_vine_sloth",
        }
    }

    /// 生物的档位。
    pub fn tier(self) -> u8 {
        match self {
            Guard::SnowElk => 1,
            Guard::CrystalBeetle | Guard::VineSloth => 2,
        }
    }

    /// 被守护的特产方块。
    pub fn guarded_block(self) -> &'static str {
        match self {
            Guard::SnowElk => "base:specialty_frost_moss",
            Guard::CrystalBeetle => "base:specialty_red_crystal",
            Guard::VineSloth => "base:specialty_resin_vine",
        }
    }

    /// 守护关系的数据条目标识。
    pub fn link_id(self) -> &'static str {
        match self {
            Guard::SnowElk => "base:guard_link_frost_moss",
            Guard::CrystalBeetle => "base:guard_link_red_crystal",
            Guard::VineSloth => "base:guard_link_resin_vine",
        }
    }

    /// 挖掉守护方块、守护者转敌对时是否伴随爆炸反应：只有藤树懒明确没有；
    /// 另外两种说明列未写，返回 `None`。
    pub fn anger_explosion(self) -> Option<bool> {
        (self == Guard::VineSloth).then_some(false)
    }

    /// 按被守护的方块反查守护生物。
    pub fn of_block(block: &str) -> Option<Guard> {
        Guard::ALL.into_iter().find(|g| g.guarded_block() == block)
    }
}

/// 三条守护关系，形状与既有 `AngerBoard::on_dig` 所需的登记表一致。
pub fn guard_links() -> Vec<GuardLink> {
    Guard::ALL
        .into_iter()
        .map(|g| GuardLink {
            block: g.guarded_block().to_owned(),
            creature: g.id().to_owned(),
        })
        .collect()
}

/// 准星事先提示：对着这个方块时要提示的守护生物；不是守护方块则不提示。
pub fn crosshair_warning(block: &str) -> Option<&'static str> {
    Guard::of_block(block).map(Guard::id)
}

/// 鹿角可以代替骨材料的用途。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoneUse {
    /// 装饰。
    Decor,
    /// 工具握柄。
    ToolHandle,
    /// 其他用途，不能替代。
    Other,
}

/// 鹿角能否代替骨材料：只用于装饰与工具握柄。
pub fn antler_replaces_bone(use_: BoneUse) -> bool {
    matches!(use_, BoneUse::Decor | BoneUse::ToolHandle)
}

/// `elks` 只驼鹿从第 `day_before` 个游戏日走到第 `day_after` 个游戏日，
/// 每跨过一次日界（换角）每只在地上留下一对；不需要击杀。日序号由调用方的日历给出。
pub fn antlers_shed(elks: u32, day_before: u64, day_after: u64) -> u64 {
    let days = day_after.saturating_sub(day_before);
    days * u64::from(elks) * u64::from(ANTLERS_PER_SHED)
}
