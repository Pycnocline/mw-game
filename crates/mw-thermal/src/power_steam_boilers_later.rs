//! 蒸汽锅炉后期内容：中型与大型蒸汽机、蒸汽罐、泄压阀、取水机、液体火箱、
//! 日照蒸馏器与手摇发电机。
//!
//! 纯整数逻辑，只依赖传入的毫秒步长；说明列写“待定”的速率由调用方以参数给出。

use crate::{heat_of, milli_heat, Burn, Ml, Mu, Units, DAY_MS};

/// 蒸汽罐初始容量（毫升）。
pub const STEAM_TANK_ML: Ml = 10_000;
/// 蒸汽机每换 1 单位消耗的蒸汽毫升数，与一代蒸汽机相同。
pub const STEAM_PER_UNIT_ML: Ml = 4;
/// 每个白天的有光时长（毫秒）：一天 1,200,000 毫秒里前 720,000 毫秒，与日照曲线的非零区间一致。
pub const DAYLIGHT_MS: u64 = 720_000;

/// 按登记 id 查蒸汽机额定输出（单位/秒）：`steam_engine_t1` 为 30，`steam_engine_t2` 为 90。
pub fn engine_rated(id: &str) -> Option<Units> {
    match id.strip_prefix("base:").unwrap_or(id) {
        "steam_engine_t1" => Some(30),
        "steam_engine_t2" => Some(90),
        _ => None,
    }
}

/// 中大型蒸汽机：每 4 毫升蒸汽换 1 单位，乏汽不回收；机内保留不足 1 毫升的余量。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engine {
    rated: Units,
    credit_mu: Mu,
}

impl Engine {
    /// 按额定输出新建。
    pub fn new(rated: Units) -> Self {
        Self {
            rated,
            credit_mu: 0,
        }
    }
    /// 推进 `dt_ms`：负载超过额定时按额定算；返回（换得的毫单位，实际用掉的蒸汽毫升）。
    pub fn advance(&mut self, dt_ms: u64, load: Units, steam_ml: Ml) -> (Mu, Ml) {
        // 1 毫升蒸汽 = 250 毫单位。
        let per_ml = 1000 / STEAM_PER_UNIT_ML;
        let want = dt_ms.saturating_mul(load.min(self.rated));
        let energy = want.min(
            steam_ml
                .saturating_mul(per_ml)
                .saturating_add(self.credit_mu),
        );
        let used = energy.saturating_sub(self.credit_mu).div_ceil(per_ml);
        self.credit_mu = self.credit_mu + used * per_ml - energy;
        (energy, used)
    }
}

/// 蒸汽罐：蒸汽专用，初始容量 10,000 毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteamTank {
    stored: Ml,
    capacity: Ml,
}

impl SteamTank {
    /// 新建空罐，容量取初始值。
    pub fn new() -> Self {
        Self {
            stored: 0,
            capacity: STEAM_TANK_ML,
        }
    }
    /// 灌入蒸汽，返回实际灌入的毫升。
    pub fn fill(&mut self, ml: Ml) -> Ml {
        let k = ml.min(self.capacity - self.stored);
        self.stored += k;
        k
    }
    /// 抽出蒸汽，返回实际抽出的毫升。
    pub fn draw(&mut self, ml: Ml) -> Ml {
        let k = ml.min(self.stored);
        self.stored -= k;
        k
    }
    /// 当前存量。
    pub fn stored(&self) -> Ml {
        self.stored
    }
    /// 容量。
    pub fn capacity(&self) -> Ml {
        self.capacity
    }
    /// 泄压阀：开启时按 `rate_ml_s` 放掉蒸汽，返回放掉的毫升；关闭时为 0。
    /// 放汽速率待定，由调用方给出；不是安全装置，罐满时不会自动开启。
    pub fn vent(&mut self, open: bool, rate_ml_s: u64, dt_ms: u64) -> Ml {
        if open {
            self.draw(rate_ml_s.saturating_mul(dt_ms) / 1000)
        } else {
            0
        }
    }
}

impl Default for SteamTank {
    fn default() -> Self {
        Self::new()
    }
}

/// 取水机：贴着水面抽水进相邻储罐或管道。速率待定，由调用方给出（毫升/秒）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaterPump {
    rate_ml_s: u64,
    carry: u64,
}

impl WaterPump {
    /// 新建，`rate_ml_s` 为速率。
    pub fn new(rate_ml_s: u64) -> Self {
        Self {
            rate_ml_s,
            carry: 0,
        }
    }
    /// 推进 `dt_ms`，目标最多还能接收 `room_ml`；返回抽出的毫升，不足 1 毫升的零头留到下次。
    pub fn advance(&mut self, dt_ms: u64, room_ml: Ml) -> Ml {
        let total = self
            .carry
            .saturating_add(self.rate_ml_s.saturating_mul(dt_ms));
        let out = (total / 1000).min(room_ml);
        self.carry = (total - out * 1000).min(999);
        out
    }
}

/// 液体火箱：规格同二级火箱（满热度产汽 60 毫升/秒），改烧液体燃料，用统一热值表。
/// 返回 `ml` 毫升该燃料的毫热；不是液体燃料返回 `None`。
pub fn liquid_firebox_mheat(fuel_id: &str, ml: u64) -> Option<u64> {
    let f = heat_of(fuel_id).filter(|f| f.burn == Burn::Liquid)?;
    Some(milli_heat(f, ml))
}

/// 日照蒸馏器在 `[from_ms, to_ms)` 内处于白天的毫秒数；夜里为 0。
pub fn still_daylight_ms(from_ms: u64, to_ms: u64) -> u64 {
    if to_ms <= from_ms {
        return 0;
    }
    // 从 0 起到 t 的累计白天：整天数 × 720,000 加当天已过的有光部分。
    let upto = |t: u64| (t / DAY_MS) * DAYLIGHT_MS + (t % DAY_MS).min(DAYLIGHT_MS);
    upto(to_ms) - upto(from_ms)
}

/// 日照蒸馏器产出的纯水毫升：白天时长 × 速率（待定，毫升/秒）。
pub fn still_output_ml(rate_ml_s: u64, from_ms: u64, to_ms: u64) -> Ml {
    rate_ml_s.saturating_mul(still_daylight_ms(from_ms, to_ms)) / 1000
}

/// 某一时刻蒸馏器是否在工作：处于一天前 720,000 毫秒的有光区间。
pub fn still_running(ms_in_day: u64) -> bool {
    ms_in_day % DAY_MS < DAYLIGHT_MS
}

/// 手摇发电机：转动时间内给能级 0 设备供电，输出待定（单位/秒由调用方给出）。
/// 返回产生的毫单位。
pub fn hand_crank_energy_mu(output_units_s: Units, cranked_ms: u64) -> Mu {
    output_units_s.saturating_mul(cranked_ms)
}

/// 手摇发电机只供能级 0 设备。
pub fn hand_crank_can_power(device_tier: u8) -> bool {
    device_tier == 0
}
