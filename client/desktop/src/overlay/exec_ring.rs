//! `/ring`：在玩家北边放一座能走一整圈的大环，传送上去，或者拆掉。

use super::Overlay;
use mw_chat::RingOp;
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    pub(super) fn ring_command(&mut self, op: RingOp, game: &mut VoxelGame) {
        match op {
            RingOp::Build => match game.spawn_garden_ring() {
                Ok(_) => self.say_ok(tr("desk.exec.ring_built")),
                Err(e) => self.say_fail(e),
            },
            RingOp::Go => match game.ring_landing() {
                Some(at) => {
                    game.teleport(at);
                    self.say_ok(tr("desk.exec.ring_go"));
                }
                None => self.say_fail(tr("desk.exec.ring_none")),
            },
            RingOp::Clear => {
                let count = game.clear_rings().to_string();
                self.say_ok(tr_args("desk.exec.ring_cleared", &[("count", &count)]));
            }
        }
    }
}
