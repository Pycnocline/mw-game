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
    // 外层 Option 表示手持请求器，内层为附加数据指向的台。
    fn orderer(&self) -> Option<Option<BlockPos>> {
        let items = self.ui.items();
        let stack = self.ui.player().held()?;
        if items.get(stack.item).key != "route_remote_orderer" {
            return None;
        }
        Some(
            items
                .entry(stack, mw_play::BIND_KEY)
                .as_deref()
                .and_then(mw_play::decode_bind)
                .map(|[x, y, z]| BlockPos::new(x, y, z)),
        )
    }

    /// 对空使用已绑定的请求器，按背包里的坐标开窗，无需先查询远处的机器。
    pub(super) fn open_orderer(&mut self, game: &VoxelGame, notices: &mut Vec<String>) {
        match self.orderer() {
            Some(Some(pos)) => self.route_window(game, pos, &[], Some(true)),
            Some(None) => notices.push(tr("ui.route.order.unbound")),
            None => {}
        }
    }

    /// 摆出调度节点页：候选是背包里有的物品种类（含节点现有设置里提到的）。
    pub(super) fn show_route(&mut self, game: &VoxelGame, pos: BlockPos, config: &[String]) {
        let order = self
            .orderer()
            .filter(|_| game.is_route_desk(pos) || config.iter().any(|s| s == "route:add:desk"))
            .map(|bound| bound == Some(pos));
        self.route_window(game, pos, config, order);
    }

    fn route_window(
        &mut self,
        game: &VoxelGame,
        pos: BlockPos,
        config: &[String],
        order: Option<bool>,
    ) {
        let items = self.ui.items();
        let mut candidates: Vec<(ItemId, String)> = Vec::new();
        let bag = &self.ui.player().inv;
        let held = (0..bag.len()).filter_map(|i| bag.get(i).map(|s| s.item));
        let mentioned = config
            .iter()
            .flat_map(|l| l.split([':', ',']))
            .filter_map(|k| items.id(k));
        for id in held.chain(mentioned) {
            if candidates.len() == 27 {
                break;
            }
            if !candidates.iter().any(|(c, _)| *c == id) {
                candidates.push((id, items.get(id).key.clone()));
            }
        }
        let player = self.ui.player();
        let disk = player
            .held()
            .filter(|s| items.get(s.item).key == "dispatch_disk")
            .map(|s| {
                let has_program = |s: mw_items::ItemStack| {
                    s.data
                        .and_then(|d| items.try_item_data(d))
                        .is_some_and(|d| d.contains_key(mw_play::PROGRAM_KEY))
                };
                let blank = bag.slots().iter().enumerate().find_map(|(i, stack)| {
                    let target = (*stack)?;
                    (i != player.selected && target.item == s.item && !has_program(target))
                        .then_some(i)
                });
                (has_program(s), blank)
            });
        let title = if order.is_some() {
            let desk = format!("{}, {}, {}", pos.x, pos.y, pos.z);
            tr_args("ui.route.order.title", &[("pos", &desk)])
        } else {
            tr("ui.route.title")
        };
        self.ui
            .ui
            .open_route(title, config, game.route_slots(), candidates);
        if let (mw_ui::Screen::Route(screen), Some(bound)) = (&mut self.ui.ui.screen, order) {
            screen.show_order(bound);
        }
        if let (mw_ui::Screen::Route(screen), Some((loaded, blank))) =
            (&mut self.ui.ui.screen, disk)
        {
            screen.show_disk(loaded, blank);
        }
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
            } else {
                let result = if spec.starts_with("disk:") || spec.starts_with("remote:") {
                    self.ui
                        .with_survival(|s| game.configure_held(s, pos, &spec))
                } else {
                    game.configure_pipe(pos, &spec)
                };
                if let Err(e) = result {
                    return tr_args("desk.vui.route_failed", &[("err", &e)]);
                }
            }
        }
        tr(if self.local.online {
            "desk.vui.route_sent"
        } else {
            "desk.vui.route_applied"
        })
    }
}
