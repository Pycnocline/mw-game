//! 按键变成驾驶操作，以及联机时和服务端来回的那份。
use super::Yard;
use crate::game::VoxelGame;
use mw_fleet::{Controls, HelmAsk, HelmTell};
use mw_player::FrameInput;
use mw_world::{ChunkPos, CHUNK_SIZE};

impl VoxelGame {
    /// 自己开的载具该报给服务端的按键；没在开时没有。
    pub fn helm_ask(&self) -> Option<HelmAsk> {
        let yard = self.dim.spaces.yard.as_ref()?;
        yard.driving?;
        yard.online.playback.helm()
    }

    /// 服务端对按键的回答。
    pub fn apply_helm(&mut self, tell: &HelmTell) {
        if let Some(yard) = self.dim.spaces.yard.as_mut() {
            yard.online.playback.hear(tell);
        }
    }

    /// 联机时一个区块刚到或变了：在本机先走的载具要重新看脚下。
    pub(crate) fn ground_arrived(&mut self, at: ChunkPos) {
        if let Some(yard) = self.dim.spaces.yard.as_mut() {
            let low = at.origin();
            let high = low.offset([CHUNK_SIZE - 1; 3]);
            for corner in [low, high] {
                yard.online.playback.ground_changed(corner);
            }
        }
    }
}

impl Yard {
    /// 坐着时把移动输入换成驾驶操作，人不再走动。
    pub(super) fn take_levers(&self, input: &mut FrameInput) -> Option<Controls> {
        self.driving?;
        let m = std::mem::take(&mut input.movement);
        input.sprint_pressed = false;
        let axis = |up: bool, down: bool| f32::from(u8::from(up)) - f32::from(u8::from(down));
        Some(Controls {
            throttle: m.forward,
            steer: m.right,
            lift: axis(m.jump, m.sprint),
            brake: m.jump && m.forward == 0.0,
            manned: true,
        })
    }
}
