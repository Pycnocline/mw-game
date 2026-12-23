//! 联机背包与拾取转发：命令按序发出；只要仍有命令在途就暂存服务端背包，落定后再覆盖预测。

#[cfg(feature = "factory")]
mod machine;
#[cfg(feature = "vault")]
mod vault;

use super::Play;
use mw_net::{PredictionId, SessionCmd};
use mw_play::{Action, RemoteCmd, Tell};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 箱子或熔炉窗口开启后定期复核目标。
const BOX_POLL_SECS: f32 = 2.0;

#[derive(Default)]
pub(super) struct RemoteInv {
    /// 已发出、回执还没到的背包与拾取命令。
    pending: BTreeSet<PredictionId>,
    /// 最近一份服务端背包：是否创造、编码字节。
    latest: Option<(bool, Vec<u8>)>,
    /// 已经问过服务端、等着开窗的箱子。
    awaiting_chest: Option<BlockPos>,
    /// 箱子或熔炉发过命令、吸物箱附近的掉落减少，等命令落定后重新取一次服务端内容。
    pub(super) chest_dirty: bool,
    /// 距上次向服务端取容器内容过去的秒数。
    box_poll: f32,
    /// 结论要告诉玩家的命令（进食、开门、睡觉）。
    tell: BTreeMap<PredictionId, Tell>,
    /// 联机机器窗口的同步状态。
    #[cfg(feature = "factory")]
    machine: machine::MachineSync,
    #[cfg(feature = "vault")]
    vault: vault::VaultSync,
}

impl RemoteInv {
    pub(super) fn offer(&mut self, creative: bool, data: Vec<u8>) {
        self.latest = Some((creative, data));
    }

    /// 返回开窗、刷新或忽略。有命令在途时保留刷新标记，等预测落定再取一次，避免错过最后一份发布。
    pub(super) fn chest_arrived(
        &mut self,
        pos: BlockPos,
        current: Option<BlockPos>,
    ) -> Option<bool> {
        if self.awaiting_chest == Some(pos) {
            self.awaiting_chest = None;
            return Some(true);
        }
        if current != Some(pos) {
            return None;
        }
        if !self.settled() {
            self.chest_dirty = true;
            return None;
        }
        Some(false)
    }

    /// 没有命令在途。
    pub(super) fn settled(&self) -> bool {
        self.pending.is_empty()
    }

    pub(super) fn chest_failed(&mut self, pos: BlockPos) {
        if self.awaiting_chest == Some(pos) {
            self.awaiting_chest = None;
        }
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
        RemoteCmd::Boat { op, id, pos_mm } => SessionCmd::Boat { op, id, pos_mm },
        RemoteCmd::Vehicle { op, id, pos } => SessionCmd::Vehicle { op, id, pos },
        RemoteCmd::Deck(edit) => SessionCmd::Deck(edit),
        RemoteCmd::Crew { post, order } => SessionCmd::Crew { post, order },
        RemoteCmd::Village {
            op,
            id,
            pos_mm,
            offer,
        } => SessionCmd::Village {
            op,
            id,
            pos_mm,
            offer,
        },
        RemoteCmd::FeedHound { actor_id } => SessionCmd::FeedHound { actor_id },
        RemoteCmd::TendAnimal { actor_id } => SessionCmd::TendAnimal { actor_id },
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
        // 只使用原格；与放置共用线上的主手命令，命中面不参与名单与工具判定。
        RemoteCmd::VacuumCard { pos }
        | RemoteCmd::ToolUse { pos }
        | RemoteCmd::FarmSweep { pos } => SessionCmd::UseBlock {
            pos,
            face: 2,
            look: mw_world::LOOK_NONE,
        },
        RemoteCmd::Eat { slot } => SessionCmd::Eat { slot },
        RemoteCmd::Door { lower } => SessionCmd::Door { lower },
        RemoteCmd::Interact { pos } => SessionCmd::Interact { pos },
        RemoteCmd::Area(corners, sneak) => SessionCmd::Area(corners, sneak),
        RemoteCmd::Chip { pos, from } => SessionCmd::Chip { pos, from },
        RemoteCmd::Sleep { bed } => SessionCmd::Sleep { bed },
        RemoteCmd::Respawn => SessionCmd::Respawn,
        RemoteCmd::Intent { system, verb, arg } => SessionCmd::Intent { system, verb, arg },
    }
}

impl Play {
    /// 每帧在界面处理完输入之后调用。
    pub(super) fn forward_remote_inventory(&mut self, dt: f32) {
        self.vui.set_online(self.net.is_some());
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
        let actions = crate::voxel_ui::translate_each(&ops, window);
        // 箱子或熔炉窗口里有翻不成命令的操作（如整格快速移入熔炉）：本机的预测服务端不认，落定后重取内容覆盖。
        let boxed = self.vui.open_box_pos().is_some();
        if boxed && actions.len() < ops.len() {
            self.remote_inv.chest_dirty = true;
        }
        let mut cmds: Vec<RemoteCmd> = actions
            .into_iter()
            .chain(self.vui.take_disposal())
            .chain(self.vui.take_refill())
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
        if let Some((pos, op)) = self.vui.take_lock_cmd() {
            cmds.push(RemoteCmd::Container {
                pos: [pos.x, pos.y, pos.z],
                kind: op.kind,
                slot: op.slot,
                count: op.count,
            });
            #[cfg(feature = "factory")]
            if self.vui.open_machine_pos() == Some(pos) {
                self.remote_inv.machine.dirty = true;
            }
        }
        if cmds
            .iter()
            .any(|c| matches!(c, RemoteCmd::Container { .. }))
        {
            self.remote_inv.chest_dirty = true;
        }
        // 蓝图和批量套配方排着的机器查询，不占开窗那一路。
        #[cfg(feature = "factory")]
        for pos in self.game.take_remote_queries() {
            session.query_machine(pos);
        }
        // 同帧切换到名单卡并右键时，让服务端先看到正确的主手。
        cmds.extend(self.game.remote_select_cmd());
        cmds.extend(self.game.remote_use_cmds());
        cmds.extend(self.game.remote_attack_cmd());
        cmds.extend(self.game.remote_pickups((dt * 1000.) as u32));
        for cmd in cmds {
            let tell = cmd.tell();
            if let Some(key) = session.send(session_cmd(cmd)) {
                self.remote_inv.pending.insert(key);
                if tell != Tell::Quiet {
                    self.remote_inv.tell.insert(key, tell);
                }
            }
        }
        // 右键了箱子：向服务端要内容，到了再开窗。
        if let Some(pos) = self.vui.take_chest_request() {
            session.query_chest([pos.x, pos.y, pos.z]);
            self.remote_inv.awaiting_chest = Some(pos);
        }
        #[cfg(feature = "factory")]
        machine::forward(session, &mut self.vui, &mut self.remote_inv, dt);
        #[cfg(feature = "vault")]
        vault::forward(session, &mut self.vui, &mut self.remote_inv, dt);
        // 熔炉窗口开着：本机按同一条规则往前推，量表才走动；隔一阵向服务端要一次，以它为准。
        if let Some(pos) = self.vui.open_furnace_pos() {
            self.game.step_remote_furnace(pos, (dt * 1000.) as u64);
        }
        // 其他人也能给正在查看的箱子上锁。操作在服务端立即过锁，闲置窗口定期收起。
        if boxed {
            self.remote_inv.box_poll += dt;
        } else {
            self.remote_inv.box_poll = 0.0;
        }
        if !self.remote_inv.pending.is_empty() {
            return;
        }
        if self.remote_inv.box_poll >= BOX_POLL_SECS {
            self.remote_inv.box_poll = 0.0;
            self.remote_inv.chest_dirty = true;
        }
        // 箱子窗口里的操作都落定了：重新取服务端内容，覆盖本机预测。
        match self.vui.open_box_pos() {
            Some(pos) if self.remote_inv.chest_dirty => {
                self.remote_inv.chest_dirty = false;
                self.remote_inv.box_poll = 0.;
                session.query_chest([pos.x, pos.y, pos.z]);
            }
            None => self.remote_inv.chest_dirty = false,
            _ => {}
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

#[cfg(all(test, feature = "farm"))]
mod farm_live;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chest_reply_during_pending_command_defers_refresh_without_opening_a_closed_window() {
        let mut inv = RemoteInv::default();
        let at = BlockPos::new(2, 3, 4);
        let key = PredictionId(std::num::NonZeroU64::MIN);
        inv.pending.insert(key);
        assert_eq!(inv.chest_arrived(at, None), None);
        assert!(!inv.chest_dirty);
        assert_eq!(inv.chest_arrived(at, Some(at)), None);
        assert!(inv.chest_dirty);
        assert!(inv.settle(key));
        assert_eq!(inv.chest_arrived(at, Some(at)), Some(false));
        inv.awaiting_chest = Some(at);
        assert_eq!(inv.chest_arrived(at, None), Some(true));
    }
}
