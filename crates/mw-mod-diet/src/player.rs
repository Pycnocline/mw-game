//! 同一份进食与饱腹状态供本地玩家和底座使用。单机文本前两列兼容旧存档。
use mw_diet::{
    combine, effective_satiety, Buffs, Category, DietRules, Hunger, Intensity, Nutrients, Variety,
    ZeroEffect,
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
    /// 按强度装满饱腹条，营养与历史为空。
    pub fn new(level: Intensity) -> Self {
        Self {
            level,
            hunger: Hunger::new(&level.preset()),
            nutrients: Nutrients::new(),
            variety: Variety::default(),
        }
    }
    /// 当前强度。
    pub fn level(&self) -> Intensity {
        self.level
    }
    /// 当下饱腹值。
    pub fn bar(&self) -> u8 {
        self.hunger.bar
    }
    /// 饱腹耗尽时的效果。
    pub fn effect(&self) -> ZeroEffect {
        self.hunger.zero_effect(&self.level.preset())
    }
    /// 按当前强度装满饱腹条，保留用餐记录。
    pub fn refill(&mut self) {
        self.hunger = Hunger::new(&self.level.preset());
    }
    /// 未授权只能调低强度。
    pub fn change_level(&mut self, to: Intensity, force: bool) -> bool {
        if self.level == to || (!force && !self.level.can_change_to(to)) {
            return false;
        }
        self.level = to;
        self.refill();
        true
    }
    /// 推进游戏毫秒，规则库保留不足一次衰减的余量。
    pub fn advance(&mut self, ms: u64) {
        self.hunger.tick(&self.level.preset(), ms);
        self.nutrients.tick(ms);
    }
    /// 饱腹未满且实际吃掉一份时记录营养和多样性。
    pub fn eat(&mut self, key: &str, satiety: u32, groups: &[Category]) -> bool {
        let p = self.level.preset();
        if p.bar_max.is_none_or(|m| self.bar() >= m) {
            return false;
        }
        self.record(key, satiety, groups);
        true
    }
    pub(super) fn record(&mut self, key: &str, satiety: u32, groups: &[Category]) -> u32 {
        let p = self.level.preset();
        let value = effective_satiety(satiety, &p);
        self.hunger.eat(&p, value);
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
    // 规则库 v1 饱腹与营养记录的最后四字节都是衰减余量。
    pub(super) fn next_decay(&self) -> Option<u64> {
        let remain = |bytes: Vec<u8>, period: u32| {
            let ms = u32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap());
            u64::from(period - ms % period)
        };
        let hunger = self
            .level
            .preset()
            .decay_ms
            .filter(|_| self.bar() > 0)
            .map(|n| remain(self.hunger.encode(), n));
        let food = (self.nutrients.vals != [0; 4]).then(|| remain(self.nutrients.encode(), 120000));
        [hunger, food].into_iter().flatten().min()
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
        let level = Intensity::decode(r.bytes()?)?;
        let hunger = Hunger::decode(r.bytes()?)?;
        let nutrients = Nutrients::decode(r.bytes()?)?;
        let variety = Variety::decode(r.bytes()?)?;
        if !r.is_empty() || hunger.bar > level.preset().bar_max.unwrap_or(0) {
            return Err("玩家饮食状态非法".into());
        }
        Ok(Self {
            level,
            hunger,
            nutrients,
            variety,
        })
    }
    /// 以“强度 饱腹值”开头。只有出现额外历史或余量时追加带版本的数据。
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let mut s = format!("{} {}", level_key(self.level), self.bar());
        let mut simple = Self::new(self.level);
        simple.hunger.bar = self.bar();
        if *self != simple {
            s.push_str(" v1:");
            for b in self.save() {
                write!(s, "{b:02x}").expect("写入字符串");
            }
        }
        s
    }
    /// 接受原两列格式或带用餐历史的扩展格式。拒绝损坏或不一致的扩展。
    pub fn from_text(text: &str) -> Option<Self> {
        let mut it = text.split_whitespace();
        let level = level_of(it.next()?)?;
        let mut state = Self::new(level);
        if let Some(bar) = it.next() {
            state.hunger.bar = bar
                .parse::<u8>()
                .ok()?
                .min(level.preset().bar_max.unwrap_or(0));
        }
        if let Some(extra) = it.next() {
            let data = extra.strip_prefix("v1:")?;
            if !data.is_ascii() || data.len() % 2 != 0 || it.next().is_some() {
                return None;
            }
            let bytes = (0..data.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&data[i..i + 2], 16).ok())
                .collect::<Option<Vec<_>>>()?;
            let full = Self::load(&bytes).ok()?;
            if state.bar() != full.bar() || level != full.level {
                return None;
            }
            return Some(full);
        }
        Some(state)
    }
}
