//! 同一份进食与饱腹状态供本地玩家和底座使用。兼容旧存档的强度键与两列文本格式。
use mw_diet::{
    combine, default_saturation_milli, effective_satiety, Activity, Buffs, Category, DietRules,
    ExhaustionRates, Hunger, Intensity, Nutrients, RegenMode, Variety, ZeroEffect, MAX_FOOD,
};
use mw_runtime::{Reader, Writer};

/// 饱腹强度的存档键。
pub fn level_key(i: Intensity) -> &'static str {
    match i {
        Intensity::Relaxed => "relaxed",
        Intensity::Standard => "standard",
        Intensity::Strict => "strict",
    }
}
/// 解析强度键。
pub fn level_of(key: &str) -> Option<Intensity> {
    [Intensity::Relaxed, Intensity::Standard, Intensity::Strict]
        .into_iter()
        .find(|&i| level_key(i) == key)
}
/// 将已登记的食物分组映射到规则库营养分类。
pub fn category(name: &str) -> Option<Category> {
    Some(match name {
        "grain" => Category::Grain,
        "produce" => Category::Produce,
        "meat_egg" => Category::MeatEgg,
        "dairy" => Category::Dairy,
        "plant_protein" => Category::PlantProtein,
        _ => return None,
    })
}

/// 玩家可观察的营养与饱腹信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nutrition {
    /// 当前饱腹值。
    pub bar: u8,
    /// 谷物、蔬果、肉蛋、乳品四条营养。
    pub nutrients: [u8; 4],
    /// 最近十二餐内的不同菜品数。
    pub variety: u32,
    /// 按本局规则合并并封顶后的增益。
    pub buffs: Buffs,
}

/// 单个玩家的饮食状态，不借用背包或世界。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerDiet {
    pub(super) level: Intensity,
    pub(super) hunger: Hunger,
    pub(super) nutrients: Nutrients,
    pub(super) variety: Variety,
}
impl PlayerDiet {
    /// 新建统一的满饱食状态（含初始饱和度 5.0 点）。
    pub fn fresh() -> Self {
        Self::new(Intensity::Standard)
    }
    /// 按统一生存规则装满饱腹条并赋初始饱和度，忽略历史强度差异。
    pub fn new(_level: Intensity) -> Self {
        let level = Intensity::Standard;
        Self {
            level,
            hunger: Hunger::full(),
            nutrients: Nutrients::new(),
            variety: Variety::default(),
        }
    }
    /// 当前归一化强度（统一为 `Standard`）。
    pub fn level(&self) -> Intensity {
        self.level
    }
    /// 当下饱腹值（`0..=20`）。
    pub fn bar(&self) -> u8 {
        self.hunger.bar
    }
    /// 当下隐藏饱和度（毫点，`0..=20_000`）。
    pub fn saturation(&self) -> u32 {
        self.hunger.saturation
    }
    /// 当下隐藏消耗累计值（微点，`0..EXHAUSTION_STEP`）。
    pub fn exhaustion(&self) -> u32 {
        self.hunger.exhaustion()
    }
    /// 当前允许的自然回血模式。
    pub fn regen_mode(&self) -> RegenMode {
        self.hunger.regen_mode()
    }
    /// HUD 饱食图标是否需要抖动警示。
    pub fn shaking(&self) -> bool {
        self.hunger.shaking()
    }
    /// 饱食限制状态。
    pub fn effect(&self) -> ZeroEffect {
        self.hunger.zero_effect(&self.level.preset())
    }
    /// 补满饱腹条并重置初始饱和度，保留用餐记录。
    pub fn refill(&mut self) {
        self.hunger = Hunger::full();
    }
    /// 饮食强度已统一，不支持运行期调整。
    pub fn change_level(&mut self, _to: Intensity, _force: bool) -> bool {
        false
    }
    /// 推进游戏毫秒：营养按游戏时间衰减，饱食不再被动按时间衰减。
    pub fn advance(&mut self, ms: u64) {
        self.nutrients.tick(ms);
    }
    /// 结算一段玩家活动量（优先扣饱和度，再扣饱食度）。
    pub fn exert(&mut self, act: &Activity) {
        self.hunger.apply_activity(act, &ExhaustionRates::default());
    }
    /// 直接结算微点消耗（例如自然回血或外部状态效果附加消耗）。
    pub fn exert_micro(&mut self, micro: u64) {
        self.hunger.exert(micro);
    }
    /// 按显式饱足、饱和度与满饱食可食标记进食。
    pub fn eat_food(
        &mut self,
        key: &str,
        satiety: u32,
        saturation_milli: u32,
        always_edible: bool,
        groups: &[Category],
    ) -> bool {
        if !always_edible && self.bar() >= MAX_FOOD {
            return false;
        }
        let p = self.level.preset();
        let value = effective_satiety(satiety, &p);
        self.hunger.eat_food(value, saturation_milli);
        self.nutrients.eat(value, groups);
        self.variety.eat(key);
        true
    }
    /// 饱腹未满且实际吃掉一份时记录营养和多样性（饱和度按类别默认系数推导）。
    pub fn eat(&mut self, key: &str, satiety: u32, groups: &[Category]) -> bool {
        let sat = default_saturation_milli(satiety, groups);
        self.eat_food(key, satiety, sat, false, groups)
    }
    pub(super) fn record(&mut self, key: &str, satiety: u32, groups: &[Category]) -> u32 {
        let p = self.level.preset();
        let value = effective_satiety(satiety, &p);
        let sat = default_saturation_milli(value, groups);
        self.hunger.eat_food(value, sat);
        self.nutrients.eat(value, groups);
        self.variety.eat(key);
        value
    }
    /// 查询营养，读操作不改变用餐历史。
    pub fn nutrition(&self, rules: &DietRules) -> Nutrition {
        Nutrition {
            bar: self.bar(),
            nutrients: self.nutrients.vals,
            variety: self.variety.distinct(),
            buffs: combine(rules, &self.nutrients, &self.variety),
        }
    }
    // 营养记录的最后四字节是衰减余量；饱食已不再按时间衰减。
    pub(super) fn next_decay(&self) -> Option<u64> {
        let remain = |bytes: Vec<u8>, period: u32| {
            let ms = u32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap());
            u64::from(period - ms % period)
        };
        (self.nutrients.vals != [0; 4]).then(|| remain(self.nutrients.encode(), 120_000))
    }
    pub(super) fn save(&self) -> Vec<u8> {
        Writer::new()
            .bytes(&self.level.encode())
            .bytes(&self.hunger.encode())
            .bytes(&self.nutrients.encode())
            .bytes(&self.variety.encode())
            .finish()
    }
    pub(super) fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let raw_level = Intensity::decode(r.bytes()?)?;
        let mut hunger = Hunger::decode(r.bytes()?)?;
        let nutrients = Nutrients::decode(r.bytes()?)?;
        let variety = Variety::decode(r.bytes()?)?;
        if !r.is_empty() || hunger.bar > MAX_FOOD {
            return Err("玩家饮食状态非法".into());
        }
        // 旧档“宽松”档位没有饱腹条（bar == 0），迁移为满饱食生存状态。
        if raw_level == Intensity::Relaxed
            && hunger.bar == 0
            && hunger.saturation == 0
            && hunger.exhaustion() == 0
        {
            hunger = Hunger::full();
        }
        Ok(Self {
            level: Intensity::Standard,
            hunger,
            nutrients,
            variety,
        })
    }
    /// 以“standard 饱腹值”开头。出现非默认饱和度、消耗余量或用餐历史时追加带版本的数据。
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let mut s = format!("{} {}", level_key(self.level), self.bar());
        let mut simple = Self::fresh();
        simple.hunger = Hunger::with_bar(self.bar());
        if *self != simple {
            s.push_str(" v1:");
            for b in self.save() {
                write!(s, "{b:02x}").expect("写入字符串");
            }
        }
        s
    }
    /// 接受原两列格式（含旧 `relaxed`/`strict`）或带用餐历史的扩展格式。拒绝损坏或不一致的扩展。
    pub fn from_text(text: &str) -> Option<Self> {
        let mut it = text.split_whitespace();
        let raw_level = level_of(it.next()?)?;
        let bar_tok = it.next();
        let extra = it.next();
        if it.next().is_some() {
            return None;
        }
        let parsed_bar = match bar_tok {
            Some(tok) => Some(tok.parse::<u8>().ok()?),
            None => None,
        };
        let mut state = Self::fresh();
        if let Some(bar) = parsed_bar {
            if !(raw_level == Intensity::Relaxed && bar == 0) {
                state.hunger = Hunger::with_bar(bar);
            }
        }
        if let Some(extra) = extra {
            let data = extra.strip_prefix("v1:")?;
            if !data.is_ascii() || data.len() % 2 != 0 {
                return None;
            }
            let bytes = (0..data.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&data[i..i + 2], 16).ok())
                .collect::<Option<Vec<_>>>()?;
            let full = Self::load(&bytes).ok()?;
            let expected_bar = if raw_level == Intensity::Relaxed && parsed_bar == Some(0) {
                MAX_FOOD
            } else {
                state.bar()
            };
            if full.bar() != expected_bar {
                return None;
            }
            return Some(full);
        }
        Some(state)
    }
}
