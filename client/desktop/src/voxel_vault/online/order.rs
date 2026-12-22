//! 联机下单窗口：计划、订单列表都来自服务端，开工、常备和撤单只发命令。

use crate::voxel_order::line;
use crate::voxel_ui::VoxelUi;
use mw_items::ItemId;
use mw_net::{PlanAsk, VaultOp};
use mw_play::{OrderView, VoxelGame};
use mw_ui::{OrderPage, PlanLine, UiAction};

impl VoxelUi {
    /// 下单相关动作。其他动作不看。
    pub(super) fn online_order_action(
        &mut self,
        game: &VoxelGame,
        at: [i32; 3],
        action: &UiAction,
    ) {
        let name = |item: u32| game.items().get(ItemId(item)).key.clone();
        match *action {
            UiAction::OrderOpen { item } => {
                self.online_terminal.plan = None;
                self.ui.ui.open_order(item);
            }
            UiAction::OrderJobs => {
                self.online_terminal.plan = None;
                self.ui.ui.open_order(0);
                self.show_remote_jobs(game);
            }
            UiAction::OrderPlan { item, qty } => {
                self.online_terminal.plan = Some(PlanAsk {
                    item: name(item),
                    qty,
                });
                self.online_terminal.refresh = true;
            }
            UiAction::OrderStart { item, qty } => {
                let item = name(item);
                let op = VaultOp::OrderStart { item, qty };
                self.online_terminal.ops.push((at, op));
                self.show_remote_jobs(game);
            }
            UiAction::OrderKeep { item, qty } => {
                let op = VaultOp::Keep {
                    item: name(item),
                    target: qty,
                };
                self.online_terminal.ops.push((at, op));
                self.show_remote_jobs(game);
            }
            UiAction::OrderCancel { id } => {
                self.online_terminal
                    .ops
                    .push((at, VaultOp::OrderCancel { id }));
            }
            _ => {}
        }
    }

    /// 换到订单列表页，内容用最近一次服务端回复。
    fn show_remote_jobs(&mut self, game: &VoxelGame) {
        let Some((_, _, view)) = self.online_terminal.open.as_ref() else {
            return;
        };
        let lines = view
            .orders
            .iter()
            .filter_map(|o| {
                Some(line(OrderView {
                    id: o.id,
                    item: game.items().id(&o.item)?.0,
                    qty: o.qty,
                    done: o.done,
                    total: o.total,
                    state: o.state,
                }))
            })
            .collect();
        if let Some(s) = self.ui.ui.order_screen() {
            s.show_jobs(lines);
        }
    }

    /// 新内容到了：刷新订单列表，或换上等着的计划。
    pub(super) fn show_remote_order(&mut self, game: &VoxelGame) {
        let Some(s) = self.ui.ui.order_screen() else {
            return;
        };
        if matches!(s.page(), OrderPage::Jobs(_)) {
            self.show_remote_jobs(game);
            return;
        }
        let plan = self
            .online_terminal
            .open
            .as_ref()
            .and_then(|o| o.2.plan.as_ref());
        let Some(plan) = plan.filter(|p| self.online_terminal.plan.as_ref() == Some(&p.ask)) else {
            return;
        };
        let lines = plan
            .rows
            .iter()
            .filter_map(|r| {
                Some(PlanLine {
                    item: game.items().id(&r.item)?.0,
                    used: r.used,
                    missing: r.missing,
                    made: r.made,
                })
            })
            .collect();
        if s.amount() == plan.ask.qty {
            s.show_plan(lines, plan.ready);
        }
        self.online_terminal.plan = None;
    }
}
