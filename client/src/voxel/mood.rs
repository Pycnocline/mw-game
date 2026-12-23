//! 每天的天色：空气里的尘、积云和高云的多少天天不同，晚霞有的金有的红；月亮八天圆缺一轮。
//! 只由第几天决定，读档、联机看到的都一样；夜里从当天慢慢换到第二天的。

/// 月亮圆缺一轮的天数。
const MONTH: u64 = 8;

/// 各项都在 0..=1。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    /// 空气里的尘。多的时候太阳还没贴地，天就红了，天边也更朦胧。
    pub dust: f32,
    /// 低处的积云：0 几乎没有，1 接近连片。
    pub heaps: f32,
    /// 高处的鳞片云和丝状云。
    pub veils: f32,
    /// 月相：0 新月，0.5 满月，中间先盈后亏。
    pub moon: f32,
}

impl Mood {
    /// 不多不少的一天，也是世界的第一天。
    pub const PLAIN: Self = Self {
        dust: 0.,
        heaps: 0.5,
        veils: 0.5,
        moon: 0.5,
    };

    /// 第 `day` 天、一天里的 `time`（0 半夜，0.5 正午）。
    pub fn at(day: u64, time: f32) -> Self {
        // 最后两小时换到第二天的，半夜正好换完。
        let t = ((time - 22. / 24.) * 12.).clamp(0., 1.);
        let (a, b) = (Self::of_day(day), Self::of_day(day.wrapping_add(1)));
        let mix = |a: f32, b: f32| a + (b - a) * t * t * (3. - 2. * t);
        Self {
            dust: mix(a.dust, b.dust),
            heaps: mix(a.heaps, b.heaps),
            veils: mix(a.veils, b.veils),
            moon: moon_on(day, time),
        }
    }

    /// 差得看不出来。
    pub fn near(&self, other: &Self) -> bool {
        let close = |a: f32, b: f32| (a - b).abs() < 0.004;
        close(self.dust, other.dust)
            && close(self.heaps, other.heaps)
            && close(self.veils, other.veils)
            && self.moon == other.moon
    }

    fn of_day(day: u64) -> Self {
        if day == 0 {
            return Self::PLAIN;
        }
        // 约一半的日子空气干净，尘很多的只有几天。
        let dust = ((roll(day, 1) - 0.5) * 2.).max(0.);
        Self {
            dust,
            heaps: roll(day, 2),
            veils: roll(day, 3),
            ..Self::PLAIN
        }
    }
}

/// 月相在正午换，那时月亮在地平线下；一整夜看到的都一样。第一夜是满月。
fn moon_on(day: u64, time: f32) -> f32 {
    let night = day % MONTH + u64::from(time >= 0.5) + MONTH / 2 - 1;
    (night % MONTH) as f32 / MONTH as f32
}

/// 第 `day` 天的第 `k` 个随机数，0..1。
fn roll(day: u64, k: u64) -> f32 {
    let mut h = day
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(k.wrapping_mul(0xd1b5_4a32_d192_ed03));
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_moon_wanes_and_comes_back() {
        assert_eq!(Mood::at(0, 0.9).moon, 0.5);
        for day in 0..20 {
            let moon = |d, t| Mood::at(d, t).moon;
            assert_eq!(moon(day, 0.9), moon(day + 1, 0.2), "{day}：半夜变了样");
            assert_eq!(moon(day, 0.9), moon(day + MONTH, 0.9));
            assert_ne!(moon(day, 0.9), moon(day + 1, 0.9));
        }
    }

    #[test]
    fn days_differ_and_midnight_does_not_jump() {
        assert_eq!(Mood::at(0, 0.5), Mood::PLAIN);
        for day in 0..200 {
            let (end, start) = (Mood::at(day, 1.), Mood::at(day + 1, 0.));
            assert!(end.near(&start), "{day}");
            for v in [start.dust, start.heaps, start.veils] {
                assert!((0. ..=1.).contains(&v), "{day} {v}");
            }
        }
        let share = |f: fn(&Mood) -> bool| {
            (1..=1000).filter(|d| f(&Mood::at(*d, 0.5))).count() as f32 / 1000.
        };
        assert!((0.4..0.6).contains(&share(|m| m.dust == 0.)));
        assert!((0.05..0.15).contains(&share(|m| m.dust > 0.8)));
        assert!((0.4..0.6).contains(&share(|m| m.heaps > 0.5)));
        assert!((0.4..0.6).contains(&share(|m| m.veils > 0.5)));
    }
}
