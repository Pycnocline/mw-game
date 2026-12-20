//! 联机背包与拾取的转发：本机操作变成服务端命令，服务端背包回来后覆盖本机预测。
//!
//! 命令都经同一条有序队列发出，所以背包操作不带修订核对。只要还有命令在途，就先攒着服务端
//! 背包，等全部落定后再装上，避免把尚未执行的操作画回去。

use super::Play;
use mw_net::{PredictionId, SessionCmd};
use mw_play::{Action, RemoteCmd, Tell};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct RemoteInv {
    /// 已发出、回执还没到的背包与拾取命令。
    pending: BTreeSet<PredictionId>,
    /// 最近一份服务端背包：是否创造、编码字节。
    latest: Option<(bool, Vec<u8>)>,
    /// 结论要告诉玩家的命令（进食、开门、睡觉）。
    tell: BTreeMap<PredictionId, Tell>,
}

impl RemoteInv {
    pub(super) fn offer(&mut self, creative: bool, data: Vec<u8>) {
        self.latest = Some((creative, data));
    }

    /// 取走这条命令的提示方式；不需要提示的命令返回 `Tell::Quiet`。
    pub(super) fn take_tell(&mut self, prediction: PredictionId) -> Tell {
        self.tell.remove(&prediction).unwrap_or(Tell::Quiet)
    }

    /// 命令有了结论。返回它是否是这里发出的命令。
    pub(super) fn settle(&mut self, prediction: PredictionId) -> bool {
        self.pending.remove(&prediction)
    }
}

fn session_cmd(cmd: RemoteCmd) -> SessionCmd {
    match cmd {
        RemoteCmd::Pickup { drop_id } => SessionCmd::Pickup { drop_id },
        RemoteCmd::Attack { actor_id } => SessionCmd::Attack { actor_id },
        RemoteCmd::Inv {
            kind,
            slot,
            slot2,
            button,
        } => SessionCmd::Inv {
            kind,
            slot,
            slot2,
            button,
            expect_rev: 0,
        },
        RemoteCmd::Craft { dim, mode } => SessionCmd::Craft { dim, mode },
        RemoteCmd::Throw { from, count, aim } => SessionCmd::Throw { from, count, aim },
        RemoteCmd::Palette { item, button } => SessionCmd::Palette { item, button },
        RemoteCmd::Container {
            pos,
            kind,
            slot,
            count,
        } => SessionCmd::Container {
            pos,
            kind,
            slot,
            count,
            expect_rev: 0,
        },
        RemoteCmd::Eat { slot } => SessionCmd::Eat { slot },
        RemoteCmd::Door { lower } => SessionCmd::Door { lower },
        RemoteCmd::Sleep { bed } => SessionCmd::Sleep { bed },
    }
}

impl Play {
    /// 每帧在界面处理完输入之后调用。
    pub(super) fn forward_remote_inventory(&mut self, dt: f32) {
        let Some(session) = &self.net else {
            // 单机：窗口里的格子操作撤销预测后经 `mw-actions` 提交。
            self.vui.stage_window_ops(&mut self.game);
            return;
        };
        // 窗口里的格子操作经共用的翻译层变成动作，背包与箱格动作都按序发给服务端。
        let window = self.vui.window();
        // 丢出的方向取发出这一刻的视线。
        let aim = self.game.throw_aim();
        let ops = self.vui.ui.take_slot_ops();
        let mut cmds: Vec<RemoteCmd> = crate::voxel_ui::translate_each(&ops, window)
            .into_iter()
            .filter_map(|action| match action {
                Action::Inv(op) => Some(RemoteCmd::Inv {
                    kind: op.kind,
                    slot: op.slot,
                    slot2: op.slot2,
                    button: op.button,
                }),
                Action::Craft { dim, mode } => Some(RemoteCmd::Craft { dim, mode }),
                Action::Throw { from, count, .. } => Some(RemoteCmd::Throw { from, count, aim }),
                Action::Palette { item, button } => Some(RemoteCmd::Palette { item, button }),
                Action::Container { pos, op } => Some(RemoteCmd::Container {
                    pos,
                    kind: op.kind,
                    slot: op.slot,
                    count: op.count,
                }),
                _ => None,
            })
            .collect();
        cmds.extend(self.game.remote_use_cmds());
        cmds.extend(self.game.remote_select_cmd());
        cmds.extend(self.game.remote_attack_cmd());
        cmds.extend(self.game.remote_pickups((dt * 1000.) as u32));
        for cmd in cmds {
            if let Some(key) = session.send(session_cmd(cmd)) {
                self.remote_inv.pending.insert(key);
                if cmd.tell() != Tell::Quiet {
                    self.remote_inv.tell.insert(key, cmd.tell());
                }
            }
        }
        if !self.remote_inv.pending.is_empty() {
            return;
        }
        let Some((creative, data)) = self.remote_inv.latest.take() else {
            return;
        };
        match self.vui.ui.adopt_server_inventory(&data, creative) {
            Ok(selected) => self.game.adopt_server_selection(selected),
            Err(e) => eprintln!("服务端背包无法装入：{e}"),
        }
    }
}
