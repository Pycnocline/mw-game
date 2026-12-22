//! 逐个右键可交互方块：机器、容器、工作台等必须能打开窗口，并截图留证。

use super::Audit;
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::{Key, Screen};
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};

impl Audit {
    /// 玩家前方 2 格、脚下同一层的格子。
    fn front_cell(&self) -> BlockPos {
        let f = self.game.player().body.pos;
        BlockPos::new(
            f.x.floor() as i32 + 2,
            f.y.floor() as i32,
            f.z.floor() as i32,
        )
    }

    fn window_open(&self) -> bool {
        !matches!(self.vui.ui.ui.screen, Screen::Hud)
    }

    fn close_window(&mut self) {
        self.press(Key::Escape);
        self.idle(2);
    }

    /// 放下 `id`，空手右键，返回窗口是否打开。
    pub fn right_click_block(&mut self, id: BlockId, name: &str) -> Result<bool, String> {
        let at = self.front_cell();
        crate::audit::put(&mut self.game, at, id)?;
        self.idle(6);
        // 瞄实际形状的中心：充电垫这类矮方块，瞄格子中心会从上面越过去。
        // 占好几格的机器给的是整台的外框，只取放下的这一格，否则会瞄到够不着的地方。
        let shape = self.game.outline_groups([at.x, at.y, at.z]);
        let (min, max) = shape
            .first()
            .and_then(|g| g.first())
            .map_or(([0.; 3], [1.; 3]), |&shape| shape);
        let (min, max) = (Vec3::from(min), Vec3::from(max));
        let mid = (min.clamp(Vec3::ZERO, Vec3::ONE) + max.clamp(Vec3::ZERO, Vec3::ONE)) * 0.5;
        self.aim(Vec3::new(at.x as f32, at.y as f32, at.z as f32) + mid);
        self.frame(&FrameInput::default());
        self.frame(&FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
        self.idle(2);
        let open = self.window_open();
        if open {
            let shot = format!("window-{}", name.replace(':', "_"));
            self.shot(&shot)?;
            self.close_window();
        }
        crate::audit::put(&mut self.game, at, AIR)?;
        self.idle(2);
        Ok(open)
    }

    /// 所有登记为可交互的方块：机器必须开窗，其余记录结果。
    pub fn usable_blocks(&mut self) -> Result<(), String> {
        self.game.set_flying(false);
        let ids: Vec<(BlockId, String)> = (1..self.game.registry().len() as u32)
            .map(BlockId)
            .filter(|&id| self.game.registry().is_usable(id))
            .filter_map(|id| Some((id, self.game.registry().def(id)?.name.clone())))
            .collect();
        for (id, name) in ids {
            let at = self.front_cell();
            crate::audit::put(&mut self.game, at, id)?;
            self.idle(6);
            #[cfg(feature = "factory")]
            let machine = self.game.industry().is_some_and(|i| i.is_machine(at));
            #[cfg(not(feature = "factory"))]
            let machine = false;
            crate::audit::put(&mut self.game, at, AIR)?;
            let open = self.right_click_block(id, &name)?;
            let station =
                self.game.recipes().all().iter().any(|r| {
                    !r.station.starts_with("vault_") && format!("base:{}", r.station) == name
                });
            if machine || station || name == "base:generator" {
                self.check(open, &format!("{name} 右键必须打开窗口"));
            } else if open {
                self.ok(&format!("可交互方块 {name} 右键打开窗口"));
            } else {
                self.lines.push(format!(
                    "- 提示　{name} 可交互但右键没有窗口（门、开关类属正常）"
                ));
            }
        }
        Ok(())
    }
}
