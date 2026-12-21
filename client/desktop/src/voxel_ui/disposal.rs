//! 记住玩家实际看到的手持堆。在确认帧只提交对应命令，背包由共享动作修改。
use super::VoxelUi;
use mw_play::{
    disposal::{confirm_bin, DisposalSummary, RECOVER_BIN},
    Action, ContainerOp, VoxelGame,
};
use mw_ui::{
    i18n::{item_def_name, tr_args},
    UiAction,
};
use mw_world::BlockPos;

pub(super) struct Pending {
    pos: BlockPos,
    confirm: Option<ContainerOp>,
}

impl VoxelUi {
    pub(super) fn show_disposal(&mut self, pos: BlockPos, summary: DisposalSummary) {
        let inv = self.ui.player();
        let items = self.ui.items();
        let confirm = confirm_bin(items, inv);
        let held = inv.held().map(|stack| {
            tr_args(
                "ui.disposal.held",
                &[
                    ("name", &item_def_name(items.get(stack.item))),
                    ("n", &stack.count.to_string()),
                ],
            )
        });
        self.local.disposal = Some(Pending { pos, confirm });
        self.ui.ui.open_disposal(held, summary.stacks);
        self.ui.notify(UiAction::Opened);
    }

    pub fn apply_disposal(&mut self, game: &mut VoxelGame, recover: bool) {
        let Some(Pending { pos, confirm }) = self.local.disposal.take() else {
            return;
        };
        let op = if recover {
            RECOVER_BIN
        } else if let Some(op) = confirm {
            op
        } else {
            return;
        };
        let action = Action::Container {
            pos: [pos.x, pos.y, pos.z],
            op,
        };
        if self.local.online {
            self.local.disposal_action = Some(action);
        } else {
            game.queue_action(action);
        }
    }

    pub fn take_disposal(&mut self) -> Option<Action> {
        self.local.disposal_action.take()
    }
}
