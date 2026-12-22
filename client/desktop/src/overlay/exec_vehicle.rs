//! `/vehicle`：在玩家北边搭一辆现成的载具，右键核心就能开。

use super::Overlay;
use mw_play::{spaces::PRESETS, VoxelGame};
use mw_ui::i18n::tr_args;
use mw_world::BlockPos;

/// 载具正中离玩家多远，格。最长的飞艇尾巴到这里还有几格。
const AHEAD: i32 = 20;
/// 地不平时最多往上抬多少格。
const LIFT: i32 = 16;

impl Overlay {
    pub(super) fn vehicle_command(&mut self, kind: Option<String>, game: &mut VoxelGame) {
        let Some(kind) = kind else {
            let list = PRESETS.join(" ");
            return self.say_ok(tr_args("desk.exec.vehicle_list", &[("list", &list)]));
        };
        let feet = game.player().body.pos.floor().as_ivec3();
        let mut result = Err(String::new());
        for up in 0..=LIFT {
            let at = BlockPos::new(feet.x, feet.y + up, feet.z - AHEAD);
            result = game.build_vehicle(&kind, at);
            if result.is_ok() {
                break;
            }
        }
        match result {
            Ok(_) => self.say_ok(tr_args("desk.exec.vehicle_built", &[("kind", &kind)])),
            Err(e) => self.say_fail(e),
        }
    }
}
