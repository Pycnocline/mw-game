//! 驱动：一个随时间变化的数，匀速走，可以平滑变速，也可以停到整数分度上。
use crate::Time;
use std::fmt;

/// 驱动的全部状态，存档和联机传这些数就够。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriveState {
    /// 这一段的起始时刻，毫秒。
    pub start_ms: i64,
    /// 起始位置。转动按圈计，平移按格计。
    pub from: f64,
    /// 起始速度，每秒。
    pub rate: f64,
    /// 变速结束后的速度，每秒。
    pub target: f64,
    /// 变速用时，毫秒。
    pub over_ms: u32,
    /// 变速结束时的位置。之后从这里按 `target` 匀速走。
    pub to: f64,
}

/// 状态不能用的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveError {
    /// 有数不是有限值。
    NotFinite,
    /// 变速用时为零。
    NoRamp,
}

impl fmt::Display for DriveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotFinite => "驱动里有不是有限值的数",
            Self::NoRamp => "变速用时不能为零",
        })
    }
}

impl std::error::Error for DriveError {}

/// 一段运动。换速度时生成新的一段，位置和速度都接得上。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive(DriveState);

impl TryFrom<DriveState> for Drive {
    type Error = DriveError;

    fn try_from(s: DriveState) -> Result<Self, DriveError> {
        if ![s.from, s.rate, s.target, s.to]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err(DriveError::NotFinite);
        }
        if s.over_ms == 0 {
            return Err(DriveError::NoRamp);
        }
        Ok(Self(s))
    }
}

impl Drive {
    /// 停在某个位置。
    #[must_use]
    pub fn resting(at: f64) -> Self {
        Self::steady(0, at, 0.0)
    }

    /// 从 `start_ms` 起匀速。
    #[must_use]
    pub fn steady(start_ms: i64, from: f64, rate: f64) -> Self {
        Self(DriveState {
            start_ms,
            from,
            rate,
            target: rate,
            over_ms: 1,
            to: from + rate / 1000.0,
        })
    }

    /// 要存盘或发送的状态。
    #[must_use]
    pub fn state(&self) -> DriveState {
        self.0
    }

    /// 某一刻的位置和每秒速度。早于起始时刻按起始时刻算。
    #[must_use]
    pub fn at(&self, now: Time) -> (f64, f64) {
        let s = &self.0;
        let over = f64::from(s.over_ms);
        let t = now.since(s.start_ms).max(0.0);
        if t >= over {
            return (s.to + s.target * (t - over) / 1000.0, s.target);
        }
        let (x, secs) = (t / over, over / 1000.0);
        let gain = s.target - s.rate;
        // 变速走的路是速度曲线 3x²-2x³ 的积分；余下的差额用两端速度都为零的曲线补上。
        let natural = |x: f64| secs * (s.rate * x + gain * x * x * x * (1.0 - x / 2.0));
        let extra = s.to - s.from - natural(1.0);
        let place = s.from + natural(x) + extra * x * x * x * (10.0 + x * (6.0 * x - 15.0));
        let slope = 30.0 * x * x * (1.0 - x) * (1.0 - x) / secs;
        let rate = s.rate + gain * x * x * (3.0 - 2.0 * x) + extra * slope;
        (place, rate)
    }

    /// 从现在起用 `over_ms` 平滑变到 `target`。用时至少一毫秒。
    #[must_use]
    pub fn retarget(&self, now_ms: i64, target: f64, over_ms: u32) -> Self {
        let (from, rate) = self.at(Time::from_ms(now_ms));
        let over_ms = over_ms.max(1);
        Self(DriveState {
            start_ms: now_ms,
            from,
            rate,
            target,
            over_ms,
            to: from + (rate + target) / 2.0 * f64::from(over_ms) / 1000.0,
        })
    }

    /// 顺着当前方向停到下一个分度上，例如每圈 4 等分，停下时方块正好能放回世界的格子。
    ///
    /// `divisions` 是每单位的等分数，`over_ms` 是最短刹车用时，`cruise` 是已经停着却没对齐时
    /// 用的平均速度。绝不倒着走；已经对齐就原地停下。实际用时可从返回值的状态里读出。
    #[must_use]
    pub fn park(&self, now_ms: i64, divisions: u32, over_ms: u32, cruise: f64) -> Self {
        let (from, rate) = self.at(Time::from_ms(now_ms));
        let step = 1.0 / f64::from(divisions.max(1));
        let forward = if rate < 0.0 { -1.0 } else { 1.0 };
        // 顺着当前方向，刹车至少要走这么远。
        let brake = rate.abs() * f64::from(over_ms.max(1)) / 2000.0;
        let slots = ((from * forward + brake) / step - 1e-9).ceil();
        let to = slots * step * forward;
        let far = (to - from).abs();
        // 刹车平均速度是当前速度的一半；太慢时改用给定的平均速度，免得拖很久。
        let pace = (rate.abs() / 2.0).max(cruise.abs()).max(1e-6);
        let over = (far / pace * 1000.0).ceil().max(f64::from(over_ms.max(1)));
        Self(DriveState {
            start_ms: now_ms,
            from,
            rate,
            target: 0.0,
            over_ms: over.min(f64::from(u32::MAX)) as u32,
            to,
        })
    }

    /// 某一刻是否已经停稳。
    #[must_use]
    pub fn settled(&self, now: Time) -> bool {
        self.0.target == 0.0 && now.since(self.0.start_ms) >= f64::from(self.0.over_ms)
    }
}
