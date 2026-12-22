//! 敌怪行动的时刻，只由游戏时间决定，与一次推进多长无关。

use super::data::{MOB_MAX_STEPS, MOB_STEP_MS};

/// `from_ms`（不含）到 `to_ms`（含）之间的行动时刻，先后排列。
/// 同一段时间不论切成几次推进，得到的时刻都一样，除非一次超过 [`MOB_MAX_STEPS`] 步。
pub fn mob_steps(from_ms: u64, to_ms: u64) -> impl Iterator<Item = u64> {
    let last = to_ms / MOB_STEP_MS;
    let first = (from_ms / MOB_STEP_MS + 1).max((last + 1).saturating_sub(MOB_MAX_STEPS));
    (first..=last).map(|n| n * MOB_STEP_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slicing_time_differently_gives_the_same_moments() {
        let whole: Vec<u64> = mob_steps(0, 1_000).collect();
        assert_eq!((whole.len(), whole[0], whole[19]), (20, 50, 1_000));
        for slice in [1, 7, 16, 50, 333] {
            let mut cut = Vec::new();
            let mut at = 0;
            while at < 1_000 {
                let to = (at + slice).min(1_000);
                cut.extend(mob_steps(at, to));
                at = to;
            }
            assert_eq!(cut, whole, "每次 {slice} 毫秒");
        }
        assert_eq!(mob_steps(50, 50).count(), 0);
    }

    #[test]
    fn a_long_gap_keeps_only_the_latest_steps() {
        let got: Vec<u64> = mob_steps(0, 1_000_000).collect();
        assert_eq!((got.len() as u64, got[0]), (MOB_MAX_STEPS, 999_050));
    }
}
