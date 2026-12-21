//! 手持加深件右键抽屉柜：给这个柜子每格加一份基础容量，成功扣一件手持物品。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::Survival;
use mw_player::FrameInput;

/// 加深件物品的标识，写在分片 logistics-drawers。
pub const DEPTH_KIT_ITEM: &str = "drawer_depth_kit";

/// 本帧右键抽屉柜且手持加深件：装上并取消开窗；装不上（已满或不是抽屉柜）照常开窗。
pub(crate) fn depth_kit_use(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    let Some(pos) = out.chest.filter(|_| input.use_pressed) else {
        return;
    };
    let Some(held) = survival.inv.held() else {
        return;
    };
    if survival.items.get(held.item).key != DEPTH_KIT_ITEM || !game.install_depth_kit(pos) {
        return;
    }
    survival.consume_placed();
    out.chest = None;
}
