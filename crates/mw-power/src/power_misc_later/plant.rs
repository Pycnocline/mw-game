//! 机组部件类：叶轮座与自动供给口、风机塔架、熔盐处理、失效芯块、气象传感器。

/// 叶轮：寿命耗尽后进入磨损状态，峰值效率减半，继续运行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rotor {
    remaining_ms: u64,
}

impl Rotor {
    /// 新叶轮，`life_ms` 为运行寿命（毫秒）。
    pub fn new(life_ms: u64) -> Self {
        Self {
            remaining_ms: life_ms,
        }
    }
    /// 剩余寿命（毫秒）。
    pub fn remaining_ms(&self) -> u64 {
        self.remaining_ms
    }
    /// 是否已磨损。
    pub fn worn(&self) -> bool {
        self.remaining_ms == 0
    }
    /// 磨损时峰值效率减半（向下取整）。
    pub fn peak_permille(&self, peak_permille: u64) -> u64 {
        if self.worn() {
            peak_permille / 2
        } else {
            peak_permille
        }
    }
}

/// 一次推进的运行报告。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunReport {
    /// 以磨损状态运行的毫秒数。
    pub worn_ms: u64,
    /// 自动换装的次数。
    pub swaps: u64,
}

/// 叶轮座：安装并更换叶轮，更换同一时刻生效，不中断运行。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RotorMount {
    rotor: Option<Rotor>,
}

impl RotorMount {
    /// 空座。
    pub fn new() -> Self {
        Self::default()
    }
    /// 当前叶轮。
    pub fn rotor(&self) -> Option<Rotor> {
        self.rotor
    }
    /// 手动更换叶轮（叶轮拆装器），同一时刻生效，返回换下的旧叶轮。
    pub fn replace(&mut self, new: Rotor) -> Option<Rotor> {
        self.rotor.replace(new)
    }
    /// 推进 `run_ms` 毫秒运行；`feeder` 为叶轮自动供给口：旧叶轮寿命耗尽的那一刻
    /// 从 `stock` 里取新叶轮（寿命 `fresh_life_ms`）换上，剩余时间算在新叶轮上，不停机。
    /// 取不到就以磨损状态继续。没有叶轮时不记磨损。
    pub fn run(
        &mut self,
        mut run_ms: u64,
        feeder: bool,
        stock: &mut u64,
        fresh_life_ms: u64,
    ) -> RunReport {
        let mut rep = RunReport::default();
        while run_ms > 0 {
            let Some(r) = self.rotor.as_mut() else { break };
            if r.remaining_ms == 0 {
                if feeder && *stock > 0 && fresh_life_ms > 0 {
                    *stock -= 1;
                    *r = Rotor::new(fresh_life_ms);
                    rep.swaps += 1;
                } else {
                    rep.worn_ms += run_ms;
                    break;
                }
            }
            let used = run_ms.min(r.remaining_ms);
            r.remaining_ms -= used;
            run_ms -= used;
        }
        rep
    }
}

/// 风机塔架段：每段把机舱抬高 1 格，返回抬高后的机舱高度。
pub fn tower_height(base_height: u32, segments: u32) -> u32 {
    base_height.saturating_add(segments)
}

/// 燃料盐处理机：废盐按给定比例（千分比，待定）分成燃料盐与增殖盐，返回（燃料盐，增殖盐）毫升。
/// 两者比例之和超过 1000 时凭空造出了物质，返回 `None`。
pub fn process_spent_salt(
    spent_ml: u64,
    fuel_permille: u64,
    breeder_permille: u64,
) -> Option<(u64, u64)> {
    if fuel_permille + breeder_permille > 1000 {
        return None;
    }
    let part = |p: u64| (u128::from(spent_ml) * u128::from(p) / 1000) as u64;
    Some((part(fuel_permille), part(breeder_permille)))
}

/// 废盐不能直接排放。
pub fn spent_salt_can_vent() -> bool {
    false
}

/// 芯块强度低于阈值（待定，由调用方给出）后变成失效芯块，不再发电。
pub fn pellet_is_spent(strength: u64, threshold: u64) -> bool {
    strength < threshold
}

/// 气象传感器输出的信号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeatherSignals {
    /// 日照强度千分比。
    pub sun_permille: u64,
    /// 是否在下雨。
    pub raining: bool,
    /// 风速。
    pub wind: u64,
}

/// 气象传感器：把日照强度、降雨与风速读成信号，数值原样输出，日照限制在 1000 以内。
pub fn weather_signals(sun_permille: u64, raining: bool, wind: u64) -> WeatherSignals {
    WeatherSignals {
        sun_permille: sun_permille.min(1000),
        raining,
        wind,
    }
}
