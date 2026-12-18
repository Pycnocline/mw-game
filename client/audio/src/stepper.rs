//! 脚步：按走过的距离出声，而不是按时间。

use crate::{Cue, Sound, Surface};

/// 走多远响一次脚步，格。
const WALK_STRIDE: f32 = 1.7;
const SPRINT_STRIDE: f32 = 2.2;

#[derive(Clone, Debug, Default)]
pub struct Stepper {
    walked: f32,
    alternate: bool,
}

impl Stepper {
    /// 本帧走了 `moved` 格（水平）。在地面上累计，到一个步幅就出一声；离地不累计也不清零。
    pub fn update(
        &mut self,
        moved: f32,
        on_ground: bool,
        sprinting: bool,
        sneaking: bool,
        surface: Surface,
    ) -> Option<Cue> {
        if !on_ground || !moved.is_finite() {
            return None;
        }
        self.walked += moved;
        let stride = if sprinting {
            SPRINT_STRIDE
        } else {
            WALK_STRIDE
        };
        if self.walked < stride {
            return None;
        }
        self.walked -= stride;
        self.alternate = !self.alternate;
        let volume = if sneaking {
            0.25
        } else if sprinting {
            0.8
        } else {
            0.55
        };
        // 左右脚音高略不同。
        let pitch = if self.alternate { 1.0 } else { 0.94 };
        Some(Cue::new(Sound::Step(surface)).volume(volume).pitch(pitch))
    }
}
