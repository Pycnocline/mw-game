//! 自己的身体，第三人称和指挥台里看得见。样子和联机时别人看到的一样。
use mw_graphics::players::Avatar;
use mw_play::VoxelGame;

/// 每走一格摆过的相位，弧度。
const STRIDE: f32 = 2.4;
/// 摆满时的速度，格每秒；摆幅，弧度。
const WALK: f32 = 4.3;
const SWING: f32 = 0.55;
/// 步子迈到哪了。
#[derive(Default)]
pub(crate) struct OwnBody {
    phase: f32,
    speed: f32,
}

impl OwnBody {
    /// 过了 `dt` 秒后的样子。每帧都要调用，看不见时也一样，换视角时步子才接得上。
    pub(crate) fn avatar(&mut self, game: &VoxelGame, dt: f32) -> Avatar<'static> {
        let me = game.stance();
        self.speed += (me.pace - self.speed) * (1.0 - (-dt.max(0.0) / 0.1).exp());
        self.phase = (self.phase + me.pace * dt * STRIDE).rem_euclid(std::f32::consts::TAU);
        Avatar {
            id: 0,
            feet: me.feet,
            turn: me.turn,
            yaw: me.yaw,
            pitch: me.pitch,
            swing: self.phase.sin() * (self.speed / WALK).min(1.0) * SWING,
            label: None,
        }
    }
}
