//! 厂房控制柜的启停按钮和港口调度台的换航线按钮：单机直接设，联机发 `Configure` 命令，权限由服务端核对。

use super::machine::KIND_CONFIGURE;
use super::{MachineCmd, VoxelUi};
use mw_play::{VoxelGame, SWITCH_OFF, SWITCH_ON};
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockPos;

/// 按钮要做的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    /// 控制柜开还是关。
    Switch(bool),
    /// 调度台换成几号航线，0 是停航。
    Lane(u16),
}

/// 按钮对应的事；不是这里管的按钮为 `None`。
fn wanted(key: &str) -> Option<Order> {
    match key {
        SWITCH_ON => Some(Order::Switch(true)),
        SWITCH_OFF => Some(Order::Switch(false)),
        lane => mw_play::parse_lane(lane).map(Order::Lane),
    }
}

/// 换航线按钮的文字；不是这种按钮为 `None`。
pub(super) fn label(key: &str) -> Option<String> {
    match mw_play::parse_lane(key)? {
        0 => Some(tr("ui.site.act.lane_off")),
        n => Some(tr_args("ui.site.act.lane", &[("n", &n.to_string())])),
    }
}

impl VoxelUi {
    /// 启动、停机或换航线。不是这类按钮返回 `None`，交给别的处理；否则返回失败提示（没有失败为空）。
    pub(super) fn press_rig(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        key: &str,
        remote: bool,
    ) -> Option<Option<String>> {
        let order = wanted(key)?;
        if remote {
            self.local.machine_cmds.push(MachineCmd {
                pos: [pos.x, pos.y, pos.z],
                kind: KIND_CONFIGURE,
                item: match order {
                    Order::Switch(on) => mw_play::switch_item(on),
                    Order::Lane(n) => mw_play::lane_item(n),
                },
                count: 1,
            });
            return Some(None);
        }
        let done = match order {
            Order::Switch(on) => game.set_plant_switch(pos, on),
            Order::Lane(n) => game.set_dock_route(pos, n),
        };
        Some((!done).then(|| tr("desk.vui.station_gone")))
    }
}
