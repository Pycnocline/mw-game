//! 精英词条（14 条）与精英奖励等级。数值型词条给出整数换算，行为型词条给出触发判定。

/// 精英词条。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affix {
    /// 灼烧：使近身目标着火。
    Scorch,
    /// 分身：半血时召出 1 个弱化复制体。
    Clone,
    /// 闪现：短距离绕背。
    Blink,
    /// 隐匿：只在黑暗处半透明。
    Stalker,
    /// 投弹：抛出会炸开的方块，不破坏方块。
    Bomber,
    /// 排斥：击退。
    Repel,
    /// 毒性：施加持续伤害。
    Toxic,
    /// 汲取：回复自身少量血量。
    Drain,
    /// 坚固：血量 ×2。
    Sturdy,
    /// 迅捷：移速 +30%。
    Swift,
    /// 重击：伤害 +50%。
    Heavy,
    /// 再生：每秒回 1 点。
    Regen,
    /// 护卫：召唤 2 个普通同类。
    Guard,
    /// 耐火：免疫火焰。
    Fireproof,
}

/// 生物数值：血量、移速与伤害（移速、伤害用调用方自定的整数单位）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stats {
    /// 最大血量。
    pub hp: u32,
    /// 移速。
    pub speed: u32,
    /// 单次伤害。
    pub damage: u32,
}

/// 把词条依次作用到基础数值：坚固血量乘 2，迅捷移速乘 130/100，重击伤害乘 150/100（向下取整）。
pub fn apply_stats(base: Stats, affixes: &[Affix]) -> Stats {
    let mut s = base;
    for a in affixes {
        match a {
            Affix::Sturdy => s.hp *= 2,
            Affix::Swift => s.speed = s.speed * 130 / 100,
            Affix::Heavy => s.damage = s.damage * 150 / 100,
            _ => {}
        }
    }
    s
}

/// 护卫词条召唤的普通同类数量。
pub const GUARD_SUMMONS: u32 = 2;
/// 分身词条召出的弱化复制体数量。
pub const CLONE_COUNT: u32 = 1;

/// 是否免疫火焰：带耐火词条。
pub fn fire_immune(affixes: &[Affix]) -> bool {
    affixes.contains(&Affix::Fireproof)
}

/// 分身是否该触发：血量降到最大血量一半以内（`hp * 2 <= max_hp`）且尚未分身过。
pub fn clone_triggers(hp: u32, max_hp: u32, already_cloned: bool) -> bool {
    !already_cloned && hp * 2 <= max_hp
}

/// 再生计时：每满 1000 游戏毫秒回 1 点，余量保留。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegenClock {
    acc_ms: u32,
}

impl RegenClock {
    /// 推进游戏时间，返回这段时间应回复的血量。
    pub fn advance(&mut self, dt_ms: u32) -> u32 {
        self.acc_ms += dt_ms;
        let n = self.acc_ms / 1000;
        self.acc_ms %= 1000;
        n
    }
}

/// 精英奖励等级（一至四）：精英掉落一个同级奖励袋。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EliteReward {
    tier: u8,
}

impl EliteReward {
    /// 指定等级 1 至 4，其他返回 `None`。
    pub fn new(tier: u8) -> Option<Self> {
        (1..=4).contains(&tier).then_some(Self { tier })
    }

    /// 掉落的奖励袋等级，与精英等级相同。
    pub fn bag_tier(&self) -> u8 {
        self.tier
    }

    /// 掉落的奖励袋个数：恒为 1。
    pub fn bag_count(&self) -> u32 {
        1
    }
}
