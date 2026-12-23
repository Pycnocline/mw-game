//! 厂房控制柜的启停按钮：单机直接设，联机发 `Configure` 命令，权限由服务端核对。

use super::machine::KIND_CONFIGURE;
use super::{MachineCmd, VoxelUi};
use mw_play::{VoxelGame, SWITCH_OFF, SWITCH_ON};
use mw_ui::i18n::tr;
use mw_world::BlockPos;

/// 按钮要把柜子开还是关；不是启停按钮为 `None`。
fn wanted(key: &str) -> Option<bool> {
    match key {
        SWITCH_ON => Some(true),
        SWITCH_OFF => Some(false),
        _ => None,
    }
}

impl VoxelUi {
    /// 启动或停机。不是这类按钮返回 `None`，交给别的处理；否则返回失败提示（没有失败为空）。
    pub(super) fn press_rig(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        key: &str,
        remote: bool,
    ) -> Option<Option<String>> {
        let on = wanted(key)?;
        if remote {
            self.local.machine_cmds.push(MachineCmd {
                pos: [pos.x, pos.y, pos.z],
                kind: KIND_CONFIGURE,
                item: mw_play::switch_item(on),
                count: 1,
            });
            return Some(None);
        }
        let done = game.set_plant_switch(pos, on);
        Some((!done).then(|| tr("desk.vui.station_gone")))
    }
}
