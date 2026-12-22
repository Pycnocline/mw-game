//! 下单窗口与游戏之间的接线：从终端页进来，算计划、开工、看进度和撤单。

use crate::voxel_ui::VoxelUi;
use mw_play::{OrderState, OrderView, VoxelGame};
use mw_ui::{OrderLine, OrderPage, PlanLine, Screen, UiAction};
use mw_world::BlockPos;

pub(crate) fn line(o: OrderView) -> OrderLine {
    let (state, stuck) = match o.state {
        OrderState::Running => ("running", false),
        OrderState::Queued => ("queued", false),
        OrderState::NoPower => ("no_power", true),
        OrderState::OutputFull => ("output_full", true),
        OrderState::NoMachine => ("no_machine", true),
        OrderState::MachineBusy => ("machine_busy", false),
        OrderState::Overdue => ("overdue", true),
        OrderState::Offline => ("offline", true),
        OrderState::StorageFull => ("storage_full", true),
        OrderState::Cancelling => ("cancelling", false),
        OrderState::Cancelled => ("cancelled", false),
        OrderState::Done => ("done", false),
        OrderState::Keeping => ("keeping", false),
        OrderState::KeepShort => ("keep_short", true),
    };
    let action = match o.state {
        OrderState::Cancelling => "abandon",
        OrderState::Cancelled | OrderState::Done => "clear",
        OrderState::Keeping | OrderState::KeepShort => "stop",
        _ => "cancel",
    };
    OrderLine {
        id: o.id,
        item: o.item,
        qty: o.qty,
        done: o.done,
        total: o.total,
        status: mw_ui::i18n::tr(&format!("ui.order.state.{state}")),
        stuck,
        action: mw_ui::i18n::tr(&format!("ui.order.action.{action}")),
    }
}

impl VoxelUi {
    fn show_orders(&mut self, game: &mut VoxelGame, term: BlockPos) {
        let lines = game.order_list(term).into_iter().map(line).collect();
        if let Some(s) = self.ui.ui.order_screen() {
            s.show_jobs(lines);
        }
    }

    /// 订单列表开着时每帧换上最新进度。
    pub(crate) fn refresh_orders(&mut self, game: &mut VoxelGame) {
        let watching = matches!(
            &self.ui.ui.screen,
            Screen::Order(s) if matches!(s.page(), OrderPage::Jobs(_))
        );
        if let Some(term) = self.terminal.as_ref().map(|t| t.0).filter(|_| watching) {
            self.show_orders(game, term);
        }
    }

    /// 处理下单窗口的动作。其他动作不看。
    pub(crate) fn order_action(&mut self, game: &mut VoxelGame, action: &UiAction) {
        let Some(term) = self.terminal.as_ref().map(|t| t.0) else {
            return;
        };
        match *action {
            UiAction::OrderOpen { item } => self.ui.ui.open_order(item),
            UiAction::OrderJobs => {
                self.ui.ui.open_order(0);
                self.show_orders(game, term);
            }
            UiAction::OrderPlan { item, qty } => {
                let Some(plan) = game.order_plan(term, item, qty) else {
                    return;
                };
                let lines = plan
                    .rows
                    .iter()
                    .map(|r| PlanLine {
                        item: r.item,
                        used: r.used,
                        missing: r.missing,
                        made: r.made,
                    })
                    .collect();
                if let Some(s) = self.ui.ui.order_screen() {
                    s.show_plan(lines, plan.ready);
                }
            }
            UiAction::OrderKeep { item, qty } => {
                if game.order_keep(term, item, qty) {
                    self.show_orders(game, term);
                }
            }
            UiAction::OrderStart { item, qty } => {
                if game.order_start(term, item, qty) {
                    self.show_orders(game, term);
                } else {
                    // 库存在看计划时变了：重新算一份给玩家看。
                    self.order_action(game, &UiAction::OrderPlan { item, qty });
                }
            }
            UiAction::OrderCancel { id } => {
                game.order_cancel(term, id);
                self.show_orders(game, term);
            }
            _ => {}
        }
    }
}
