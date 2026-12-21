//! 护符、收纳袋、水行刻印、谐台踏板与棒头。

/// 谐盾护符吸收的伤害量。
pub const SHIELD_HP: u32 = 20;
/// 谐盾护符脱战后回满的时间（游戏毫秒）。
pub const SHIELD_RECOVER_MS: u64 = 30_000;
/// 滋养护符的冷却（游戏毫秒）。
pub const NOURISH_COOLDOWN_MS: u64 = 10_000;
/// 远伸护符增加的交互距离（格）。
pub const REACH_BONUS: u32 = 2;
/// 随身收纳袋格数。
pub const POUCH_SLOTS: usize = 27;
/// 单品囊容量。
pub const SINGLE_CAP: u32 = 4_096;
/// 水行刻印每秒扣的生质（毫升）。
pub const SWIM_ML_PER_S: u64 = 1;
/// 水行刻印的水中速度加成（百分数）。
pub const SWIM_BONUS_PCT: u32 = 50;
/// 谐台踏板存在时间（游戏毫秒）。
pub const PLATFORM_MS: u64 = 60_000;
/// 谐台踏板每次耗流。
pub const PLATFORM_FLOW: u32 = 1;
/// 换位棒头一次最多换的方块数。
pub const SWAP_MAX: u32 = 9;
/// 换位棒头每次耗刚。
pub const SWAP_RIGID: u32 = 2;
/// 铺设棒头一次铺的方块数（3×3）。
pub const FILL_BLOCKS: u32 = 9;
/// 铺设棒头每次耗流。
pub const FILL_FLOW: u32 = 3;
/// 照明棒头每次耗流。
pub const LIGHT_FLOW: u32 = 1;

/// 谐盾护符：吸收 20 点伤害后失效，脱战 30 秒回满，不耗谐质。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shield {
    left: u32,
    quiet_ms: u64,
}

impl Default for Shield {
    fn default() -> Self {
        Self::new()
    }
}

impl Shield {
    /// 满值的护盾。
    pub fn new() -> Self {
        Self {
            left: SHIELD_HP,
            quiet_ms: 0,
        }
    }

    /// 受到 `dmg` 点伤害，返回穿过护盾的伤害；受击重新计脱战时间。
    pub fn hit(&mut self, dmg: u32) -> u32 {
        self.quiet_ms = 0;
        let soaked = dmg.min(self.left);
        self.left -= soaked;
        dmg - soaked
    }

    /// 经过 `dt_ms` 毫秒；脱战（`in_combat` 为假）累计满 30 秒回满。
    pub fn step(&mut self, dt_ms: u64, in_combat: bool) {
        if in_combat {
            self.quiet_ms = 0;
        } else if self.left < SHIELD_HP {
            self.quiet_ms += dt_ms;
            if self.quiet_ms >= SHIELD_RECOVER_MS {
                *self = Self::new();
            }
        }
    }

    /// 剩余可吸收的伤害。
    pub fn left(&self) -> u32 {
        self.left
    }
}

/// 滋养护符：饥饿值低于一半时自动食用背包里指定的食物，每 10 秒至多 1 次。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nourish {
    cooldown_ms: u64,
}

impl Nourish {
    /// 经过 `dt_ms` 毫秒；需要进食且有食物且冷却完毕返回 `true` 并重新计冷却。
    pub fn step(&mut self, dt_ms: u64, hunger: u32, max_hunger: u32, has_food: bool) -> bool {
        self.cooldown_ms = self.cooldown_ms.saturating_sub(dt_ms);
        let eat = self.cooldown_ms == 0 && has_food && hunger * 2 < max_hunger;
        if eat {
            self.cooldown_ms = NOURISH_COOLDOWN_MS;
        }
        eat
    }
}

/// 远伸护符：方块交互距离 +2 格，可在界面关闭。
pub fn reach(base: u32, enabled: bool) -> u32 {
    base + if enabled { REACH_BONUS } else { 0 }
}

/// 随身收纳袋：27 格个人库存，随身携带，不与背包合并。每格一种物品，堆叠上限由调用方给。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pouch {
    slots: Vec<Option<(String, u32)>>,
}

impl Default for Pouch {
    fn default() -> Self {
        Self {
            slots: vec![None; POUCH_SLOTS],
        }
    }
}

impl Pouch {
    /// 放入物品，先补已有同种的格再占空格，返回放不下的件数。
    pub fn insert(&mut self, id: &str, mut n: u32, stack_max: u32) -> u32 {
        for pass in 0..2 {
            for slot in &mut self.slots {
                match slot {
                    Some((k, c)) if pass == 0 && k == id => {
                        let add = n.min(stack_max - *c);
                        *c += add;
                        n -= add;
                    }
                    None if pass == 1 && n > 0 => {
                        let add = n.min(stack_max);
                        *slot = Some((id.to_owned(), add));
                        n -= add;
                    }
                    _ => {}
                }
            }
        }
        n
    }

    /// 某种物品的总件数。
    pub fn count(&self, id: &str) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|(k, _)| k == id)
            .map(|(_, c)| *c)
            .sum()
    }

    /// 已用格数。
    pub fn used(&self) -> usize {
        self.slots.iter().flatten().count()
    }
}

/// 单品囊：只存一种方块，至多 4,096 个，手持直接放置。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SingleBag {
    block: Option<String>,
    count: u32,
}

impl SingleBag {
    /// 放入方块；空囊记住种类，之后只收同种。返回放不下或种类不符的件数。
    pub fn put(&mut self, id: &str, n: u32) -> u32 {
        match &self.block {
            Some(k) if k != id => return n,
            None => self.block = Some(id.to_owned()),
            _ => {}
        }
        let add = n.min(SINGLE_CAP - self.count);
        self.count += add;
        n - add
    }

    /// 手持放置一个，返回方块标识；空了则种类解除。
    pub fn place_one(&mut self) -> Option<String> {
        let id = self.block.clone()?;
        self.count -= 1;
        if self.count == 0 {
            self.block = None;
        }
        Some(id)
    }

    /// 当前件数。
    pub fn count(&self) -> u32 {
        self.count
    }
}

/// 水行刻印：水中移动速度 +50%，每秒扣 1 毫升，上岸自动停止；账户不足也停止。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Swim {
    on: bool,
    carry_milli: u64,
}

impl Swim {
    /// 启用。
    pub fn enable(&mut self) {
        self.on = true;
    }

    /// 经过 `dt_ms` 毫秒；不在水里则停止且不扣费；否则按每秒 1 毫升扣费，扣不起就停。
    /// 返回水中速度千分比。
    pub fn step(&mut self, dt_ms: u64, in_water: bool, balance_ml: &mut u32) -> u32 {
        if !self.on || !in_water {
            self.on = false;
            self.carry_milli = 0;
            return 1_000;
        }
        let milli = self.carry_milli + dt_ms * SWIM_ML_PER_S;
        let due = (milli / 1000) as u32;
        if due > *balance_ml {
            self.on = false;
            self.carry_milli = 0;
            return 1_000;
        }
        *balance_ml -= due;
        self.carry_milli = milli % 1000;
        1_000 + SWIM_BONUS_PCT * 10
    }
}

/// 谐台踏板：手持放置一块半透明踏板，存在 60 秒后消失；每次放置耗 1 流。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Platform {
    age_ms: u64,
}

impl Platform {
    /// 经过 `dt_ms` 毫秒，返回是否已消失。
    pub fn step(&mut self, dt_ms: u64) -> bool {
        self.age_ms += dt_ms;
        self.age_ms >= PLATFORM_MS
    }
}

/// 换位棒头：把点击的相连同种方块（至多 9 个）换成背包中的另一种。
/// 返回（换掉的数量，耗刚）；背包里新方块不够时只换够的数量，原方块入背包。无可换时不耗刚。
pub fn swap_focus(connected: u32, in_bag: u32) -> (u32, u32) {
    let n = connected.min(SWAP_MAX).min(in_bag);
    (n, if n > 0 { SWAP_RIGID } else { 0 })
}

/// 铺设棒头：在点击面铺一块 3×3、取自背包的同种方块。
/// 返回（铺下的数量，耗流）；背包不够就铺能铺的，一块都铺不了不耗流。
pub fn fill_focus(in_bag: u32) -> (u32, u32) {
    let n = in_bag.min(FILL_BLOCKS);
    (n, if n > 0 { FILL_FLOW } else { 0 })
}
