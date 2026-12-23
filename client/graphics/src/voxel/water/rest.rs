//! 水面一直被挡住时，波形图隔几帧才更新一次。

/// 隔这么多帧更新一次，水面刚露出来的几帧里波形最多旧这么久。
const EVERY: u32 = 8;

/// 波形图已经几帧没更新。
pub(super) struct Rest(u32);

impl Rest {
    /// 第一次必定更新。
    pub fn new() -> Self {
        Self(EVERY)
    }

    /// 这一帧要不要更新。`covered` 是水面有没有被挡住，露着就每帧都更新。
    pub fn due(&mut self, covered: bool) -> bool {
        self.0 += 1;
        let due = !covered || self.0 >= EVERY;
        if due {
            self.0 = 0;
        }
        due
    }

    /// 这一帧完全不画水。隔了多久说不准，下次必定更新。
    pub fn leave(&mut self) {
        self.0 = EVERY;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covered_water_updates_now_and_then_and_at_once_when_it_returns() {
        let mut rest = Rest::new();
        assert!(rest.due(true), "刚建好时先更新");
        assert!((0..20).all(|_| rest.due(false)), "露着时每帧都更新");
        let done = (0..EVERY * 5).filter(|_| rest.due(true)).count();
        assert_eq!(done, 5);
        assert!(!rest.due(true));
        assert!(rest.due(false), "一露出来就更新");
        rest.leave();
        assert!(rest.due(true), "离开过视野，回来先更新");
    }
}
