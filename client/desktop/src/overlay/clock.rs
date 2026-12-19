//! 昼夜时钟：24 小时制，可以设定、拨快和停住。

pub struct DayClock {
    hours: f32,
    frozen: bool,
}

impl Default for DayClock {
    fn default() -> Self {
        // 开局是早上，和原来 0.3 天的起点一致。
        Self {
            hours: 0.3 * 24.,
            frozen: false,
        }
    }
}

impl DayClock {
    /// 按权威环境快照同步显示时刻，保持原有冻结标志不变。
    pub fn sync_from_environment(&mut self, view: &mw_world::environment::EnvironmentView) {
        let denom = view.day_length_ms.max(1) as f64;
        self.set((view.phase_ms as f64 / denom * 24.0) as f32);
    }

    pub fn set(&mut self, hours: f32) {
        self.hours = hours.rem_euclid(24.);
    }

    pub fn freeze(&mut self, on: bool) {
        self.frozen = on;
    }

    pub fn frozen(&self) -> bool {
        self.frozen
    }

    /// 渲染器用的一天中的位置：0 午夜，0.25 日出，0.5 正午，0.75 日落。
    pub fn fraction(&self) -> f32 {
        self.hours / 24.
    }

    pub fn is_day(&self) -> bool {
        (6. ..18.).contains(&self.hours)
    }

    /// `07:12`。
    pub fn text(&self) -> String {
        let total = (self.hours * 60.) as u32 % (24 * 60);
        format!("{:02}:{:02}", total / 60, total % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_formats_and_freezes() {
        let mut c = DayClock::default();
        assert_eq!(c.text(), "07:12");
        c.set(24.5);
        assert_eq!(c.text(), "00:30");
        c.freeze(true);
        assert!(c.frozen());
        c.set(-0.5);
        assert_eq!(c.text(), "23:30");
        assert!(!c.is_day());
        c.set(12.);
        assert!(c.is_day() && (c.fraction() - 0.5).abs() < 1e-6);
    }
}
