//! 飞行速度条的刻度换算：条上位置（0..=1）对应速度（方块每秒），0 表示自动。

/// 最左边这一段是“自动”。
pub const AUTO_END: f32 = 0.1;
const SLOW: f32 = 2.0;
const FAST: f32 = 200.0;
/// 吸附的常用速度，同时是条上的刻度。
pub const MARKS: [f32; 6] = [5.0, 11.0, 22.0, 50.0, 100.0, 200.0];
const SNAP: f32 = 0.02;

/// 速度在条上的位置。慢速段分得细。
pub fn spot_of(speed: f32) -> f32 {
    if speed <= 0.0 {
        return AUTO_END * 0.5;
    }
    let t = (speed.clamp(SLOW, FAST) / SLOW).ln() / (FAST / SLOW).ln();
    AUTO_END + t * (1.0 - AUTO_END)
}

/// 条上位置对应的速度，靠近刻度时吸过去。
pub fn speed_at(spot: f32) -> f32 {
    if spot < AUTO_END {
        return 0.0;
    }
    if let Some(mark) = MARKS.iter().find(|m| (spot_of(**m) - spot).abs() < SNAP) {
        return *mark;
    }
    let t = ((spot - AUTO_END) / (1.0 - AUTO_END)).clamp(0.0, 1.0);
    (SLOW * (FAST / SLOW).powf(t)).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_and_auto() {
        assert_eq!(speed_at(0.0), 0.0);
        assert_eq!(speed_at(AUTO_END), 2.0);
        assert_eq!(speed_at(1.0), 200.0);
        assert_eq!(speed_at(spot_of(0.0)), 0.0);
    }

    #[test]
    fn marks_snap_and_other_speeds_round_trip() {
        for mark in MARKS {
            assert_eq!(speed_at(spot_of(mark) + SNAP * 0.5), mark);
        }
        for speed in [2.0, 8.0, 35.0, 150.0] {
            assert_eq!(speed_at(spot_of(speed)), speed);
        }
    }
}
