//! 调度节点页：摆出节点现有的模块，应用时把完整的新设置逐条写回这一格。
//!
//! 页面只改文本；写入走 `VoxelGame::configure_pipe`，联机时同样的文本经 Configure 命令发给服务端，
//! 与分拣名单共用一条路。

use super::VoxelUi;
use mw_items::ItemId;
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::{RouteChoice, UiAction};
use mw_world::BlockPos;

impl VoxelUi {
    /// 摆出调度节点页：候选是背包里有的物品种类（含节点现有设置里提到的）。
    pub(super) fn show_route(&mut self, game: &VoxelGame, pos: BlockPos, config: &[String]) {
        let items = self.ui.items();
        let mut candidates: Vec<(ItemId, String)> = Vec::new();
        let bag = &self.ui.player().inv;
        let held = (0..bag.len()).filter_map(|i| bag.get(i).map(|s| s.item));
        let mentioned = config
            .iter()
            .flat_map(|l| l.split([':', ',']))
            .filter_map(|k| items.id(k));
        for id in held.chain(mentioned) {
            if !candidates.iter().any(|(c, _)| *c == id) {
                candidates.push((id, items.get(id).key.clone()));
            }
        }
        self.ui.ui.open_route(
            tr("ui.route.title"),
            config,
            game.route_slots(),
            candidates,
        );
        self.route_at = Some(pos);
        self.ui.notify(UiAction::Opened);
    }

    /// 调度节点页点了“应用”：完整设置逐条写进这一格，返回给玩家看的提示。
    pub fn apply_route(&mut self, game: &mut VoxelGame, choice: RouteChoice) -> String {
        let Some(pos) = self.route_at.take() else {
            return String::new();
        };
        for spec in choice.lines {
            if self.local.online {
                self.local.machine_cmds.push(super::machine::MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: super::machine::KIND_CONFIGURE,
                    item: spec,
                    count: 1,
                });
            } else if let Err(e) = game.configure_pipe(pos, &spec) {
                return tr_args("desk.vui.route_failed", &[("err", &e)]);
            }
        }
        tr("desk.vui.route_applied")
    }
}
