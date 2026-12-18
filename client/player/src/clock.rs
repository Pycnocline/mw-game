//! 固定步长累加器。物理按固定频率推进，渲染用 `alpha` 在相邻两步之间插值。

#[derive(Clone, Debug)]
pub struct FixedClock {
    dt: f32,
    max_steps: u32,
    acc: f32,
}

impl FixedClock {
    pub fn new(hz: f32, max_steps: u32) -> Self {
        Self {
            dt: 1.0 / hz,
            max_steps,
            acc: 0.0,
        }
    }

    pub fn dt(&self) -> f32 {
        self.dt
    }

    /// 累加一帧时间，返回本帧应执行的物理步数。积压超过上限时丢弃多余时间。
    pub fn advance(&mut self, frame_dt: f32) -> u32 {
        self.acc += frame_dt.max(0.0);
        let steps = ((self.acc / self.dt) as u32).min(self.max_steps);
        self.acc = if steps == self.max_steps {
            0.0
        } else {
            self.acc - steps as f32 * self.dt
        };
        steps
    }

    /// 当前帧在上一步与最新一步之间的位置，0..1。
    pub fn alpha(&self) -> f32 {
        (self.acc / self.dt).clamp(0.0, 1.0)
    }
}
