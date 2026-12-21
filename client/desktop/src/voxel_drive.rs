//! 磁盘驱动器窗口和游戏之间的接线：右键盘架打开，点盘位取出或把手持的盘插进空位。
//!
//! 界面只交出意图（`DriveEject`、`DriveInsert`），这里借游戏的盘架入口执行，再把新盘位换给界面。

use crate::voxel_ui::VoxelUi;
use mw_play::{DriveSlot, Mode, VoxelGame};
use mw_ui::{DriveDisk, UiAction};
use mw_world::BlockPos;

fn disks(slots: Vec<Option<DriveSlot>>) -> Vec<Option<DriveDisk>> {
    slots
        .into_iter()
        .map(|d| {
            d.map(|d| DriveDisk {
                item: d.item,
                name: d.name,
                used: d.used,
                cap: d.cap,
                fluid: d.fluid,
            })
        })
        .collect()
}

impl VoxelUi {
    /// 位置是盘架就打开驱动器窗口，返回是否打开了。
    pub(crate) fn open_drive(&mut self, game: &mut VoxelGame, pos: BlockPos) -> bool {
        let Some(slots) = game.drive_slots(pos) else {
            return false;
        };
        self.ui.ui.open_drive(disks(slots));
        self.drive = Some(pos);
        self.ui.notify(UiAction::Opened);
        true
    }

    fn refresh_drive(&mut self, game: &mut VoxelGame) {
        let Some(pos) = self.drive else { return };
        match game.drive_slots(pos) {
            Some(slots) => self.ui.ui.set_drive_disks(disks(slots)),
            None => {
                // 盘架在窗口开着时被拆了。
                self.drive = None;
                self.ui.ui.close();
                self.ui.notify(UiAction::Closed);
            }
        }
    }

    /// 驱动器窗口的动作：取出盘放进背包（放不下就插回原位），或把手持的盘插进空位。
    pub(crate) fn drive_action(&mut self, game: &mut VoxelGame, action: &UiAction) {
        let Some(pos) = self.drive else { return };
        match action {
            UiAction::DriveEject { slot } => {
                if let Some(stack) = game.drive_eject(pos, *slot) {
                    let rest = self.ui.with_survival(|s| s.give_all([stack]));
                    if !rest.is_empty() {
                        game.drive_insert(pos, *slot, stack);
                    }
                }
            }
            UiAction::DriveInsert { slot } => {
                let held = self.ui.with_survival(|s| s.inv.held());
                if held.is_some_and(|h| game.drive_insert(pos, *slot, h)) {
                    self.ui.with_survival(|s| {
                        if s.mode == Mode::Survival {
                            let at = s.inv.selected;
                            s.inv.inv.take_from(at, 1);
                        }
                    });
                }
            }
            _ => return,
        }
        self.refresh_drive(game);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::{ItemId, ItemStack};
    use mw_play::disk_for;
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

    fn count(vui: &mut VoxelUi, key: u32) -> u32 {
        vui.ui.with_survival(|s| s.inv.inv.count(ItemId(key)))
    }

    #[test]
    fn drive_window_ejects_a_disk_to_the_bag_and_inserts_the_held_one_back() {
        let mut g = game();
        let f = g.player().body.pos;
        let rack = BlockPos::new(f.x as i32 + 3, f.y as i32 + 6, f.z as i32);
        let b = g.registry().lookup("base:vault_rack").unwrap();
        g.set_block(rack, b);
        g.frame(&FrameInput::default(), 0.016);
        g.vault()
            .unwrap()
            .racks()
            .insert(rack, 2, disk_for("vault_disk_1").unwrap())
            .unwrap();
        let mut vui = VoxelUi::new(&g).unwrap();
        vui.open_terminal(&mut g, rack);
        let Screen::Drive(s) = &vui.ui.ui.screen else {
            panic!("盘架应当开驱动器窗口")
        };
        assert!(s.disks()[2].is_some() && s.disks()[0].is_none());
        assert_eq!(s.totals().1, 6_000, "一级物品盘容量 6,000");

        vui.ui
            .with_survival(|s| *s.inv = mw_items::PlayerInv::new());
        vui.vault_action(&mut g, &UiAction::DriveEject { slot: 2 });
        let disk = g.items().id("vault_disk_1").unwrap().0;
        assert_eq!(count(&mut vui, disk), 1, "盘进了背包");
        let Screen::Drive(s) = &vui.ui.ui.screen else {
            panic!()
        };
        assert!(s.disks()[2].is_none(), "窗口显示取后的盘位");

        vui.ui.with_survival(|s| {
            let at = s.inv.selected;
            s.inv.inv.set(at, Some(ItemStack::new(ItemId(disk), 1)));
        });
        vui.vault_action(&mut g, &UiAction::DriveInsert { slot: 5 });
        let Screen::Drive(s) = &vui.ui.ui.screen else {
            panic!()
        };
        assert!(s.disks()[5].is_some(), "手持的盘插进了空位");
        assert_eq!(count(&mut vui, disk), 0);
    }
}
