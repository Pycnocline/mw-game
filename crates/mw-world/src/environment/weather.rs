//! 天气规格与开放注册表。

use super::cycle::natural_span;
use std::collections::HashMap;

/// 内置天气：晴朗。
pub const WEATHER_CLEAR: &str = "base:clear";
/// 内置天气：降雨。
pub const WEATHER_RAIN: &str = "base:rain";
/// 内置天气：雷暴。
pub const WEATHER_THUNDER: &str = "base:thunder";

/// 一种天气的静态规格，由底座或玩法包通过 [`WeatherRegistry`] 登记。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeatherSpec {
    /// 稳定标识，格式为 `namespace:path`。
    pub id: String,
    /// 对天空光等级的扣减值，范围 `0..=15`。
    pub sky_light_penalty: u8,
    /// 降水强度百分比，范围 `0..=100`。
    pub precipitation: u8,
    /// 润湿程度百分比，范围 `0..=100`。
    pub wetness: u8,
    /// 是否伴随雷暴。
    pub thunder: bool,
    /// 是否允许在白天入睡跳过至黎明。
    pub allow_sleep: bool,
}

/// 天气注册表：内置晴、雨、雷三项，并向玩法包开放扩展。
#[derive(Clone, Debug)]
pub struct WeatherRegistry {
    specs: Vec<WeatherSpec>,
    index: HashMap<String, usize>,
}

impl Default for WeatherRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl WeatherRegistry {
    /// 创建注册表并登记内置天气（`base:clear`、`base:rain`、`base:thunder`）。
    pub fn new() -> Self {
        let mut reg = Self {
            specs: Vec::new(),
            index: HashMap::new(),
        };
        let builtins = [
            (WEATHER_CLEAR, 0, 0, 0, false, false),
            (WEATHER_RAIN, 3, 60, 80, false, false),
            (WEATHER_THUNDER, 6, 100, 100, true, true),
        ];
        for b in builtins {
            let _ = reg.register(WeatherSpec {
                id: b.0.into(),
                sky_light_penalty: b.1,
                precipitation: b.2,
                wetness: b.3,
                thunder: b.4,
                allow_sleep: b.5,
            });
        }
        reg
    }

    /// 登记新天气。校验 `namespace:path`、去重并限制参数范围。
    pub fn register(&mut self, spec: WeatherSpec) -> Result<(), String> {
        if !valid_id(&spec.id) {
            return Err(format!("非法天气标识：{}", spec.id));
        }
        if self.index.contains_key(&spec.id) {
            return Err(format!("重复天气标识：{}", spec.id));
        }
        if spec.sky_light_penalty > 15 || spec.precipitation > 100 || spec.wetness > 100 {
            return Err(format!("天气参数越界：{}", spec.id));
        }
        self.index.insert(spec.id.clone(), self.specs.len());
        self.specs.push(spec);
        Ok(())
    }

    /// 按标识查询天气规格。
    pub fn get(&self, id: &str) -> Option<&WeatherSpec> {
        self.index.get(id).map(|&i| &self.specs[i])
    }

    /// 查询某一游戏时刻的自然天气。自然轮换只含内置三项，其他已登记天气只能
    /// 显式设置。手动设置或睡觉后的保持期由宿主用实际环境快照覆盖。
    pub fn natural_at(&self, seed: u64, sim_ms: u64) -> Option<&WeatherSpec> {
        self.get(natural_span(seed, sim_ms).id)
    }

    /// 按登记顺序返回全部天气规格。
    pub fn all(&self) -> &[WeatherSpec] {
        &self.specs
    }

    /// 已登记天气数量。
    pub fn len(&self) -> usize {
        self.specs.len()
    }

    /// 注册表是否为空。
    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }
}

pub(crate) fn valid_id(id: &str) -> bool {
    let ok = |s: &str| {
        let mut b = s.bytes();
        b.next().is_some_and(|c| c.is_ascii_lowercase())
            && !s.ends_with('_')
            && !s.contains("__")
            && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    };
    id.split_once(':').is_some_and(|(ns, p)| ok(ns) && ok(p))
}
