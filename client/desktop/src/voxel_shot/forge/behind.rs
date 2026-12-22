//! 站在熔星炉的环上用第三人称拍自己。
use super::{Stage, FPS};
use glam::Vec3;
use mw_player::{FrameInput, ViewMode};

impl Stage {
    /// 站在甲板上跟着环转，转到底部、侧面和顶部时各拍背面和正面。
    pub(super) fn portraits(&mut self) -> Result<(), String> {
        self.board(u32::MAX)?;
        for _ in 0..FPS * 20 {
            let (_, p) = self.game.on_space().ok_or("从环上掉下来了")?;
            let off = (24.0 - p.x + 16.0).rem_euclid(32.0) - 16.0;
            if p.z < 12.0 {
                break;
            }
            let way = match off.abs() < 1.0 {
                true => [1.0, 0.0],
                false => [0.0, off.signum()],
            };
            self.advance(1, u32::MAX, way)?;
        }
        let look = &mut self.game.player_mut().look;
        look.yaw += 0.9;
        look.pitch = -0.12;
        for (name, height) in [("底部", -0.97), ("侧面", 0.0), ("顶部", 0.97)] {
            self.wait(name, |g| {
                let up = g.stance().turn * Vec3::Y;
                (up.y + height).abs() < 0.03
            })?;
            for view in [ViewMode::Back, ViewMode::Front] {
                self.reel.view = view;
                self.light();
                let still = FrameInput::default();
                self.reel.take(&mut self.game, &mut self.gpu, &still)?;
            }
        }
        Ok(())
    }
}
