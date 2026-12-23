//! 一个物理步的报告结构与速度逼近辅助。

use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    /// 自最高点下落的距离。
    pub fall: f32,
    /// 触地瞬间的竖直速度（正数）。
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepReport {
    pub jumped: bool,
    pub landed: Option<Landing>,
    pub entered_liquid: bool,
    pub left_liquid: bool,
    pub stepped_up: bool,
}

impl StepReport {
    pub fn merge(&mut self, o: StepReport) {
        self.jumped |= o.jumped;
        self.landed = o.landed.or(self.landed);
        self.entered_liquid |= o.entered_liquid;
        self.left_liquid |= o.left_liquid;
        self.stepped_up |= o.stepped_up;
    }
}

pub(crate) fn toward(cur: Vec2, target: Vec2, max: f32) -> Vec2 {
    let d = target - cur;
    let len = d.length();
    if len <= max {
        target
    } else {
        cur + d / len * max
    }
}

pub(crate) fn toward_f(cur: f32, target: f32, max: f32) -> f32 {
    cur + (target - cur).clamp(-max, max)
}
