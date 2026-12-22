//! 机柜窗口和游戏之间的接线：右键机柜打开；点插槽时手持部件就装入，否则拆下放进背包。

use crate::voxel_ui::VoxelUi;
use mw_play::{CabinetPanel, Mode, VoxelGame};
use mw_ui::{CabinetData, CabinetPart, UiAction};
use mw_world::BlockPos;

fn data(panel: CabinetPanel) -> CabinetData {
    CabinetData {
        slots: panel
            .slots
            .into_iter()
            .map(|s| {
                let part =
                    |p: Option<(u32, String)>| p.map(|(item, name)| CabinetPart { item, name });
                s.parts.into_iter().map(part).collect()
            })
            .collect(),
        units: panel.units,
        order_slots: panel.order_slots,
        power: panel.power,
    }
}

impl VoxelUi {
    /// 位置是机柜就打开机柜窗口，返回是否打开了。
    pub(crate) fn open_cabinet(&mut self, game: &mut VoxelGame, pos: BlockPos) -> bool {
        let Some(panel) = game.cabinet_panel(pos) else {
            return false;
        };
        self.ui.ui.open_cabinet(data(panel));
        self.cabinet = Some(pos);
        self.ui.notify(UiAction::Opened);
        true
    }

    /// 机柜窗口的点击。
    pub(crate) fn cabinet_action(&mut self, game: &mut VoxelGame, action: &UiAction) {
        let (Some(pos), UiAction::CabinetClick { slot }) = (self.cabinet, action) else {
            return;
        };
        let held = self.ui.with_survival(|s| s.inv.held());
        if held.is_some_and(|h| game.cabinet_put(pos, *slot, h)) {
            self.ui.with_survival(|s| {
                if s.mode == Mode::Survival {
                    let at = s.inv.selected;
                    s.inv.inv.take_from(at, 1);
                }
            });
        } else {
            let parts = game.cabinet_take(pos, *slot);
            let rest = self.ui.with_survival(|s| s.give_all(parts));
            game.cabinet_park(rest);
        }
        match game.cabinet_panel(pos) {
            Some(panel) => self.ui.ui.set_cabinet(data(panel)),
            None => {
                // 机柜在窗口开着时被拆了。
                self.cabinet = None;
                self.ui.ui.close();
                self.ui.notify(UiAction::Closed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::{ItemId, ItemStack};
    use mw_player::FrameInput;
    use mw_stream::StreamConfig;
    use mw_ui::Screen;
    use mw_world::BlockRegistry;

    fn game() -> VoxelGame {
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
        for _ in 0..300 {
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        g
    }

    fn hold(vui: &mut VoxelUi, g: &VoxelGame, key: &str) {
        let id = g.items().id(key).unwrap().0;
        vui.ui.with_survival(|s| {
            let at = s.inv.selected;
            s.inv.inv.set(at, Some(ItemStack::new(ItemId(id), 1)));
        });
    }

    fn click(vui: &mut VoxelUi, g: &mut VoxelGame, slot: usize) -> CabinetData {
        vui.vault_action(g, &UiAction::CabinetClick { slot });
        let Screen::Cabinet(s) = &vui.ui.ui.screen else {
            panic!("机柜窗口应当开着")
        };
        s.data().clone()
    }

    #[test]
    fn stacked_cabinet_assembles_a_server_and_takes_it_apart() {
        let mut g = game();
        let f = g.player().body.pos;
        let low = BlockPos::new(f.x as i32 + 3, f.y as i32 + 6, f.z as i32);
        let high = BlockPos::new(low.x, low.y + 1, low.z);
        let cabinet = g.registry().lookup("base:rack_cabinet").unwrap();
        g.set_block(low, cabinet);
        g.set_block(high, cabinet);
        g.frame(&FrameInput::default(), 0.016);

        let mut vui = VoxelUi::new(&g).unwrap();
        vui.open_terminal(&mut g, high);
        let Screen::Cabinet(s) = &vui.ui.ui.screen else {
            panic!("机柜应当开机柜窗口")
        };
        assert_eq!(s.data().slots.len(), 4, "两格叠成一柜");
        vui.ui
            .with_survival(|s| *s.inv = mw_items::PlayerInv::new());
        for part in [
            "rack_server",
            "rack_cpu_t1",
            "rack_mem_t2",
            "rack_soft_scheduler",
        ] {
            hold(&mut vui, &g, part);
            click(&mut vui, &mut g, 3);
            vui.ui
                .with_survival(|s| *s.inv = mw_items::PlayerInv::new());
        }
        // 订单调度：一档处理器 8 份算力，二档内存 4 个调度位。
        let data = click_data(&vui);
        assert_eq!((data.units, data.order_slots, data.power), (8, 4, 19));

        let data = click(&mut vui, &mut g, 3);
        assert!(data.slots[3].is_empty(), "空手点击整台拆下");
        for part in [
            "rack_server",
            "rack_cpu_t1",
            "rack_mem_t2",
            "rack_soft_scheduler",
        ] {
            let id = g.items().id(part).unwrap();
            let n = vui.ui.with_survival(|s| s.inv.inv.count(ItemId(id.0)));
            assert_eq!(n, 1, "{part} 回到背包");
        }
    }

    fn click_data(vui: &VoxelUi) -> CabinetData {
        let Screen::Cabinet(s) = &vui.ui.ui.screen else {
            panic!()
        };
        s.data().clone()
    }
}
