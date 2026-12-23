//! 站在熔星炉的环上用第三人称拍自己。
use super::{Stage, FPS};
use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival};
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
                false => [0.0, off.signum() as f32],
            };
            self.advance(1, u32::MAX, way)?;
        }
        let look = &mut self.game.player_mut().look;
        look.yaw += 0.9;
        look.pitch = -0.12;
        self.machines()?;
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

    /// 照玩家的做法瞄着甲板，在身前一左一右放两台机器和一台发电机。
    fn machines(&mut self) -> Result<(), String> {
        let (items, _) = default_items().map_err(|e| e.to_string())?;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let look = self.game.player().look;
        for (name, aside) in [("generator", -0.75), ("crusher", 0.0), ("press_t2", 0.75)] {
            let item = items.id(name).ok_or_else(|| format!("没有物品 {name}"))?;
            inv.inv.set(0, Some(ItemStack::new(item, 1)));
            let eye = &mut self.game.player_mut().look;
            (eye.yaw, eye.pitch) = (look.yaw + aside, -0.42);
            for use_pressed in [false, true, false] {
                let click = FrameInput {
                    use_pressed,
                    use_held: use_pressed,
                    ..FrameInput::default()
                };
                let mut own = Survival {
                    inv: &mut inv,
                    items: &items,
                    mode: Mode::Creative,
                };
                let out = self.game.frame_with(&click, 1.0 / FPS as f32, &mut own);
                out.notices.iter().for_each(|n| eprintln!("{name}：{n}"));
            }
        }
        self.game.player_mut().look = look;
        Ok(())
    }
}
