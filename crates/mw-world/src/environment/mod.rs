//! 确定性世界时间、天气注册表与环境快照。
//!
//! 模拟时钟 `sim_ms` 与视觉太阳偏移 `solar_offset_ms` 解耦：
//! `/time set` 与睡觉仅修改 `solar_offset_ms`，绝不改动 `sim_ms`。

mod cycle;
mod weather;

pub use cycle::{natural_span, WeatherSpan, RAIN_SPELL_MS, THUNDER_SPELL_MS, WEATHER_GAP_MS};
pub use weather::{WeatherRegistry, WeatherSpec, WEATHER_CLEAR, WEATHER_RAIN, WEATHER_THUNDER};

/// 默认一昼夜长度：20 分钟（1,200,000 毫秒）。
pub const DEFAULT_DAY_MS: u64 = 1_200_000;

const MAGIC: [u8; 4] = *b"MWEN";
const VERSION: u32 = 2;
/// 手动设天气或睡觉放晴后保持的时长，之后回到自然周期。
pub const WEATHER_HOLD_MS: u64 = RAIN_SPELL_MS.1;
const MAX_ID_LEN: usize = 128;
const MAX_DAY_MS: u64 = i64::MAX as u64;

/// 常见昼夜时刻。相位比例与渲染端天空曲线保持一致（`0.0` 为午夜）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeOfDay {
    /// 日出（0.25）。
    Sunrise,
    /// 白天起点（0.30，对应 07:12）。
    Day,
    /// 正午（0.50）。
    Noon,
    /// 日落（0.75）。
    Sunset,
    /// 夜晚（0.875，对应 21:00）。
    Night,
    /// 午夜（0.00）。
    Midnight,
}

impl TimeOfDay {
    /// 返回该时刻在长度为 `day_length_ms` 的昼夜中的毫秒相位。
    pub fn phase_ms(self, day_length_ms: u64) -> u64 {
        let d = day_length_ms as u128;
        let scaled = match self {
            Self::Midnight => 0,
            Self::Sunrise => d / 4,
            Self::Day => (d * 3) / 10,
            Self::Noon => d / 2,
            Self::Sunset => (d * 3) / 4,
            Self::Night => (d * 7) / 8,
        };
        scaled as u64
    }
}

/// 供渲染、光照、音效和玩法包消费的只读环境快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentView {
    /// 权威模拟时钟（毫秒）。
    pub sim_ms: u64,
    /// 当前视觉昼夜序号，从 `0` 开始。
    pub day_index: u64,
    /// 当前昼夜相位（毫秒），范围 `0..day_length_ms`。
    pub phase_ms: u64,
    /// 一昼夜长度（毫秒）。
    pub day_length_ms: u64,
    /// 当前是否处于夜晚。
    pub is_night: bool,
    /// 当前天气标识。
    pub weather: String,
    /// 对天空光等级的扣减值，范围 `0..=15`。
    pub sky_light_penalty: u8,
    /// 降水强度百分比，范围 `0..=100`。
    pub precipitation: u8,
    /// 润湿程度百分比，范围 `0..=100`。
    pub wetness: u8,
    /// 是否伴随雷暴。
    pub thunder: bool,
    /// 是否允许此时入睡。
    pub allow_sleep: bool,
}

/// 世界环境状态：保存模拟时钟、太阳偏移与当前天气标识。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Environment {
    day_length_ms: u64,
    sim_ms: u64,
    solar_offset_ms: i64,
    weather_hold_until_ms: u64,
    weather: String,
}

impl Environment {
    /// 创建初始环境状态，默认晴朗且两个时钟均为 0。
    pub fn new(day_length_ms: u64) -> Result<Self, String> {
        if day_length_ms == 0 || day_length_ms > MAX_DAY_MS {
            return Err(format!("无效昼夜长度：{day_length_ms}"));
        }
        Ok(Self {
            day_length_ms,
            sim_ms: 0,
            solar_offset_ms: 0,
            weather_hold_until_ms: 0,
            weather: WEATHER_CLEAR.into(),
        })
    }

    /// 权威模拟时钟（毫秒）。
    pub fn sim_ms(&self) -> u64 {
        self.sim_ms
    }

    /// 视觉昼夜偏移量（毫秒）。
    pub fn solar_offset_ms(&self) -> i64 {
        self.solar_offset_ms
    }

    /// 当前昼夜相位（毫秒），范围 `0..day_length_ms`。
    pub fn phase_ms(&self) -> u64 {
        (self.sim_ms as i128 + self.solar_offset_ms as i128).rem_euclid(self.day_length_ms as i128)
            as u64
    }

    /// 当前视觉昼夜序号。
    pub fn day_index(&self) -> u64 {
        (self.sim_ms as i128 + self.solar_offset_ms as i128)
            .div_euclid(self.day_length_ms as i128)
            .max(0) as u64
    }

    /// 当前是否处于夜晚。
    pub fn is_night(&self) -> bool {
        let p = self.phase_ms();
        p < TimeOfDay::Sunrise.phase_ms(self.day_length_ms)
            || p >= TimeOfDay::Sunset.phase_ms(self.day_length_ms)
    }

    /// 当前天气保持到的模拟时刻；早于它时自然周期不改天气。
    pub fn weather_hold_until_ms(&self) -> u64 {
        self.weather_hold_until_ms
    }

    /// 当前天气标识。
    pub fn weather(&self) -> &str {
        &self.weather
    }

    /// 显式切换天气；标识必须在注册表中存在。保持 [`WEATHER_HOLD_MS`] 后回到自然周期。
    pub fn set_weather(&mut self, id: &str, reg: &WeatherRegistry) -> Result<(), String> {
        if reg.get(id).is_none() {
            return Err(format!("未知天气标识：{id}"));
        }
        self.hold_weather(id);
        Ok(())
    }

    /// 将视觉昼夜相位调至目标值：仅调整 `solar_offset_ms`，不修改 `sim_ms`。
    pub fn set_time_of_day(&mut self, target_phase_ms: u64) {
        self.shift_to(target_phase_ms as i128, false);
    }

    /// 尝试睡觉至下一次日出；仅在夜晚或允许入睡的天气中成功，且不修改 `sim_ms`。
    /// 睡醒时雨和雷暴停止。
    pub fn try_sleep_to_dawn(&mut self, reg: &WeatherRegistry) -> Result<u64, &'static str> {
        if !self.is_night() && !reg.get(&self.weather).is_some_and(|w| w.allow_sleep) {
            return Err("只能在夜晚或允许入睡的天气中睡觉");
        }
        if self.weather != WEATHER_CLEAR {
            self.hold_weather(WEATHER_CLEAR);
        }
        Ok(self.shift_to(
            TimeOfDay::Sunrise.phase_ms(self.day_length_ms) as i128,
            true,
        ))
    }

    /// 推进模拟时钟至 `sim_ms`；保持期结束后按种子决定的自然周期切换天气。
    pub fn advance_to(&mut self, sim_ms: u64, seed: u64, reg: &WeatherRegistry) {
        if sim_ms <= self.sim_ms {
            return;
        }
        self.sim_ms = sim_ms;
        if sim_ms >= self.weather_hold_until_ms {
            if let Some(spec) = reg.natural_at(seed, sim_ms) {
                if spec.id != self.weather {
                    self.weather.clone_from(&spec.id);
                }
            }
        }
    }

    /// 生成只读环境快照；若当前天气未登记则回退晴朗参数并保留原标识。
    pub fn view(&self, reg: &WeatherRegistry) -> EnvironmentView {
        let s = reg.get(&self.weather).or_else(|| reg.get(WEATHER_CLEAR));
        EnvironmentView {
            sim_ms: self.sim_ms,
            day_index: self.day_index(),
            phase_ms: self.phase_ms(),
            day_length_ms: self.day_length_ms,
            is_night: self.is_night(),
            weather: self.weather.clone(),
            sky_light_penalty: s.map_or(0, |v| v.sky_light_penalty),
            precipitation: s.map_or(0, |v| v.precipitation),
            wetness: s.map_or(0, |v| v.wetness),
            thunder: s.is_some_and(|v| v.thunder),
            allow_sleep: s.is_some_and(|v| v.allow_sleep),
        }
    }

    /// 编码为确定性小端字节序列。
    pub fn to_bytes(&self) -> Vec<u8> {
        let id = self.weather.as_bytes();
        let mut out = Vec::with_capacity(44 + id.len());
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        for v in [self.day_length_ms, self.sim_ms, self.solar_offset_ms as u64] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.weather_hold_until_ms.to_le_bytes());
        out.extend_from_slice(&(id.len() as u32).to_le_bytes());
        out.extend_from_slice(id);
        out
    }

    /// 从小端字节序列还原并校验边界与标识格式。
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let (h, rest) = bytes.split_at_checked(36).ok_or("环境数据长度不足")?;
        let version = u32::from_le_bytes([h[4], h[5], h[6], h[7]]);
        if h[0..4] != MAGIC || !(1..=VERSION).contains(&version) {
            return Err("环境数据魔数或版本不匹配".into());
        }
        // 版本 1 没有保持时刻。
        let (hold, len, rest) = if version == 1 {
            (0, [h[32], h[33], h[34], h[35]], rest)
        } else {
            let (tail, rest) = rest.split_at_checked(8).ok_or("环境数据长度不足")?;
            let mut hold = [0; 8];
            hold[..4].copy_from_slice(&h[32..36]);
            hold[4..].copy_from_slice(&tail[..4]);
            let len = [tail[4], tail[5], tail[6], tail[7]];
            (u64::from_le_bytes(hold), len, rest)
        };
        let u64_at = |o: usize| -> Result<u64, String> {
            h[o..o + 8]
                .try_into()
                .map(u64::from_le_bytes)
                .map_err(|_| "环境数据切片长度错误".into())
        };
        let day_length_ms = u64_at(8)?;
        if day_length_ms == 0 || day_length_ms > MAX_DAY_MS {
            return Err(format!("无效昼夜长度：{day_length_ms}"));
        }
        let id_len = u32::from_le_bytes(len) as usize;
        if id_len > MAX_ID_LEN || rest.len() != id_len {
            return Err("天气标识长度无效或存在多余字节".into());
        }
        let weather = std::str::from_utf8(rest)
            .map_err(|_| "天气标识不是合法 UTF-8")?
            .to_owned();
        if !weather::valid_id(&weather) {
            return Err(format!("非法天气标识：{weather}"));
        }
        Ok(Self {
            day_length_ms,
            sim_ms: u64_at(16)?,
            solar_offset_ms: u64_at(24)? as i64,
            weather_hold_until_ms: hold,
            weather,
        })
    }

    fn hold_weather(&mut self, id: &str) {
        self.weather = id.to_owned();
        self.weather_hold_until_ms = self.sim_ms.saturating_add(WEATHER_HOLD_MS);
    }

    fn shift_to(&mut self, target: i128, force_forward: bool) -> u64 {
        let day = self.day_length_ms as i128;
        let mut delta = (target.rem_euclid(day) - self.phase_ms() as i128).rem_euclid(day);
        if force_forward && delta == 0 {
            delta = day;
        }
        self.solar_offset_ms = self
            .solar_offset_ms
            .checked_add(delta as i64)
            .unwrap_or_else(|| (self.solar_offset_ms as i128 + delta).rem_euclid(day) as i64);
        delta as u64
    }
}
