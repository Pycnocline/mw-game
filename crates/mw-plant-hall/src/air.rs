//! 洁净度：按游戏时间推进的整数模型。

/// 开门瞬间降到的洁净度。
pub const DOOR_DROP_TO: u8 = 70;
/// 断电时每秒下降的点数。
pub const FALL_PER_SECOND: u64 = 1;
/// 升速上限，单位千分之一点每秒（暂定：四倍基准）。
pub const MAX_RISE_MILLI: u64 = 4000;

/// 内部单位：百万分之一点。升速以千分点每秒计，乘毫秒后正好是整数。
const POINT: u64 = 1_000_000;

/// 本段时间内厂房的供给状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supply {
    /// 门全部关闭。
    pub sealed: bool,
    /// 过滤器有电。
    pub powered: bool,
    /// 过滤总风量。
    pub airflow: u64,
    /// 内部格数。
    pub volume: u64,
    /// 过滤等级决定的洁净度上限。
    pub ceiling: u8,
}

impl Supply {
    /// 升速，千分之一点每秒：风量等于体积时为每秒 1 点。
    pub fn rise_milli(&self) -> u64 {
        if self.volume == 0 {
            return 0;
        }
        (self.airflow.saturating_mul(1000) / self.volume).min(MAX_RISE_MILLI)
    }
}

/// 一间厂房的洁净度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Air {
    units: u64,
}

impl Air {
    /// 由存档值恢复。
    pub fn from_units(units: u64) -> Self {
        Self {
            units: units.min(100 * POINT),
        }
    }

    /// 从整数百分比建立。
    pub fn at(percent: u8) -> Self {
        Self::from_units(u64::from(percent) * POINT)
    }

    /// 存档值。
    pub fn units(&self) -> u64 {
        self.units
    }

    /// 向下取整的百分比，开工判断与良率用它。
    pub fn percent(&self) -> u8 {
        (self.units / POINT) as u8
    }

    /// 门打开的瞬间。
    pub fn open_door(&mut self) {
        self.units = self.units.min(u64::from(DOOR_DROP_TO) * POINT);
    }

    /// 外壳破损。
    pub fn breach(&mut self) {
        self.units = 0;
    }

    /// 推进 `ms` 毫秒游戏时间。断电下降；通电且密封时向上限上升；开门时不升。
    /// 高于上限（换了低等级过滤器）时按下降速度回落到上限。
    pub fn advance(&mut self, ms: u64, supply: Supply) {
        let fall = ms.saturating_mul(FALL_PER_SECOND * 1000);
        if !supply.powered {
            self.units = self.units.saturating_sub(fall);
            return;
        }
        let ceiling = u64::from(supply.ceiling.min(100)) * POINT;
        if self.units > ceiling {
            self.units = self.units.saturating_sub(fall).max(ceiling);
        } else if supply.sealed {
            let rise = ms.saturating_mul(supply.rise_milli());
            self.units = self.units.saturating_add(rise).min(ceiling);
        }
    }
}

/// 开工时锁定的每批芯片片数；低于 90 不开工。
pub fn chips_per_batch(percent: u8) -> Option<u32> {
    match percent {
        99.. => Some(8),
        95..=98 => Some(7),
        90..=94 => Some(6),
        _ => None,
    }
}
