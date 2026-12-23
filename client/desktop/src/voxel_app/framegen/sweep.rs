//! 试玩场景里让玩家匀速左右平移：画面一直在动，才看得出插帧有没有用。

use crate::voxel_app::Play;

/// 每秒移动多少格，离起点最远多少格。
const SPEED: f64 = 8.;
const REACH: f64 = 20.;

/// 平移的起点和方向。
pub struct Sweep {
    origin: f64,
    forward: bool,
}

impl Sweep {
    #[cfg(any(test, feature = "trials"))]
    pub fn new(origin: f64) -> Self {
        Self {
            origin,
            forward: true,
        }
    }

    /// 从 `x` 走一步，返回新位置。
    fn step(&mut self, x: f64, dt: f32) -> f64 {
        let next = x + if self.forward { SPEED } else { -SPEED } * f64::from(dt);
        if (next - self.origin).abs() >= REACH {
            self.forward = next < self.origin;
        }
        next
    }
}

impl Play {
    /// 每帧推着玩家走。玩家自己在移动、开着界面时不动，之后从新位置接着来。
    pub(in crate::voxel_app) fn sweep(&mut self, input: &mw_player::FrameInput, dt: f32) {
        let Some(sweep) = &mut self.generation.sweep else {
            return;
        };
        if self.vui.ui.open() {
            return;
        }
        let body = &mut self.game.player_mut().body;
        if input.movement.forward != 0. || input.movement.right != 0. {
            sweep.origin = body.pos.x;
            return;
        }
        body.pos.x = sweep.step(body.pos.x, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_turns_back_at_both_ends_and_keeps_its_speed() {
        let mut s = Sweep::new(100.);
        let (mut x, mut low, mut high) = (100., f64::MAX, f64::MIN);
        for _ in 0..2000 {
            let next = s.step(x, 0.01);
            assert!(((next - x).abs() - SPEED * 0.01).abs() < 1e-3);
            x = next;
            (low, high) = (low.min(x), high.max(x));
        }
        assert!((79.5..80.5).contains(&low) && (119.5..120.5).contains(&high));
    }
}
