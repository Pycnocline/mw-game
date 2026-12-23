//! 单机窗口：界面照常在本地预测，帧末把预测撤销，改由 `mw-actions` 提交并以权威结果为准。
//!
//! 每帧画界面前取一份背包与箱格快照；画完后取走格子操作并翻成动作（见 `window_ops`）。
//! 全部翻得了、且预测只动了背包主格、光标、副手格、收纳包格、锁定标记和箱格，就把这些撤销回快照，动作进队列，
//! 下一帧开头由 `base:actions` 钩子按到达序提交。只要有一条翻不了、或预测碰了别的字段
//! （合成格、升级槽、背部槽……），就保留预测，仍走原来的直接写路径。
//! 联机时这些记录由 `remote_inv` 发给服务端，本模块不介入。

use super::window_ops::translate;
use super::VoxelUi;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{VoxelGame, FURNACE_SLOTS};
use mw_world::BlockPos;

/// 画界面前的快照。
pub(super) struct Pre {
    inv: PlayerInv,
    chest: Option<(BlockPos, Vec<Option<ItemStack>>)>,
}

/// 单机窗口的预测快照与已翻译、等下一帧提交的动作。
#[derive(Default)]
pub(super) struct Local {
    pre: Option<Pre>,
    pub(super) staged: Vec<mw_play::Action>,
    /// 联机局等宿主发给服务端的补货动作。
    pub(super) refill: Vec<mw_play::Action>,
    /// 已经排成 `Throw` 请求的窗口外丢出，界面随后发出的同一堆 `Drop` 不再直接丢。
    thrown: Vec<ItemStack>,
    /// 关窗退回已排成 `GridClear`：界面算出的放不下的那几堆 `Drop` 一律不直接丢，物品留在格里。
    swallow_drops: bool,
    /// 联机局：右键箱子不直接开窗，先记下坐标等宿主向服务端查询内容。
    pub(super) online: bool,
    /// 服务端就在本进程里、只有自己一人，暂停菜单能停住时间。
    pub(super) hosted: bool,
    pub(super) disposal: Option<super::disposal::Pending>,
    pub(super) disposal_action: Option<mw_play::Action>,
    pub(super) chest_request: Option<BlockPos>,
    /// 联机局：右键机器先记下坐标，宿主向服务端查询窗口内容。
    #[cfg(feature = "factory")]
    pub(super) machine_request: Option<BlockPos>,
    /// 面件窗口打开时读到的规则原文，转到名单页时带过去。
    #[cfg(feature = "factory")]
    pub(super) cover_rule: Option<String>,
    /// 正在名单页上编规则的推送件。
    #[cfg(feature = "factory")]
    pub(super) cover_rules_at: Option<super::covers::CoverRules>,
    /// 联机时等服务端给现值的面件窗口；后一项表示查询已发出。
    #[cfg(feature = "factory")]
    pub(super) cover_query: Option<(mw_play::sorter_api::cover::CoverTarget, bool)>,
    /// 联机机器窗口这一帧攒下的命令，宿主取走后发给服务端。
    #[cfg(feature = "factory")]
    pub(super) machine_cmds: Vec<super::machine::MachineCmd>,
}

/// 预测只许动主格、光标、副手格、收纳包格和锁定标记，其余背包字段须不变。
fn only_covered_changed(pre: &PlayerInv, post: &PlayerInv) -> bool {
    let mut probe = post.clone();
    probe.inv = pre.inv.clone();
    probe.cursor = pre.cursor;
    probe.off = pre.off.clone();
    probe.pack = pre.pack.clone();
    probe.upgrades = pre.upgrades.clone();
    probe.back = pre.back.clone();
    probe.grid = pre.grid.clone();
    probe.trinkets = pre.trinkets.clone();
    probe.armor = pre.armor.clone();
    probe.locked = pre.locked.clone();
    probe == *pre
}

impl VoxelUi {
    /// 画界面前调用：窗口开着就记下快照。
    pub(super) fn snapshot_window(&mut self, game: &mut VoxelGame) {
        self.local.pre = None;
        self.local.swallow_drops = false;
        if !self.ui.window_open() {
            return;
        }
        let chest = self.container_pos().and_then(|pos| {
            let slots = if self.chest.is_some() {
                let shared = game.chest_at(pos)?;
                let chest = shared.read().unwrap_or_else(|e| e.into_inner());
                chest.slots().to_vec()
            } else {
                let shared = game.furnace_at(pos)?;
                let f = shared.read().unwrap_or_else(|e| e.into_inner());
                (0..FURNACE_SLOTS).map(|i| f.slot(i)).collect()
            };
            Some((pos, slots))
        });
        self.local.pre = Some(Pre {
            inv: self.ui.player().clone(),
            chest,
        });
    }

    /// 单机每帧画完界面后调用：能翻成动作的格子操作撤销预测并排队，其余保留预测。
    pub fn stage_window_ops(&mut self, game: &mut VoxelGame) {
        let ops = self.ui.take_slot_ops();
        let Some(pre) = self.local.pre.take() else {
            return;
        };
        if ops.is_empty() {
            return;
        }
        let Some(mut actions) = translate(&ops, self.window()) else {
            return;
        };
        if actions.is_empty() || !only_covered_changed(&pre.inv, self.ui.player()) {
            return;
        }
        // 撤销预测：背包与箱格回到快照，由动作按规则重做。
        let restored = pre.inv.clone();
        self.ui.with_survival(|s| {
            s.items.set_stack_factor(restored.stack_factor(s.items));
            *s.inv = restored;
        });
        if let Some((pos, slots)) = pre.chest {
            if self.chest.is_some() {
                let Some(shared) = game.chest_at(pos) else {
                    return;
                };
                let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
                if !chest.restore_slots(slots) {
                    return;
                }
            } else {
                // 熔炉只换槽内物品，燃烧状态由模拟步推进，不在预测里。
                let Some(shared) = game.furnace_at(pos) else {
                    return;
                };
                let mut f = shared.write().unwrap_or_else(|e| e.into_inner());
                for (i, stack) in slots.into_iter().enumerate() {
                    f.set_slot(i, stack, u32::MAX);
                }
            }
        }
        // 丢出的方向取提交这一刻的视线；记下界面随后会发出的同一堆 `Drop`。
        let aim = game.throw_aim();
        let cursor = pre.inv.cursor.0;
        for action in &mut actions {
            if let mw_play::Action::Throw { count, aim: a, .. } = action {
                *a = aim;
                if let Some(c) = cursor {
                    self.local.thrown.push(c.with_count(*count));
                }
            }
        }
        if actions
            .iter()
            .any(|a| matches!(a, mw_play::Action::Inv(i) if i.kind == 7))
        {
            self.local.swallow_drops = true;
        }
        self.local.staged.extend(actions);
    }

    /// 界面发出的窗口外丢出若已排成请求，返回真并销掉这条记录，调用方不应再直接丢。
    pub(crate) fn swallow_drop(&mut self, stack: ItemStack) -> bool {
        if self.local.swallow_drops {
            return true;
        }
        match self.local.thrown.iter().position(|t| *t == stack) {
            Some(i) => {
                self.local.thrown.remove(i);
                true
            }
            None => false,
        }
    }

    /// 帧开头调用：把排队的动作交给游戏，并取走上一批的结果，被拒的写进诊断日志。
    pub(super) fn submit_staged(&mut self, game: &mut VoxelGame) {
        if !self.local.online {
            if let Some((pos, op)) = self.take_lock_cmd() {
                self.local.staged.push(mw_play::Action::Container {
                    pos: [pos.x, pos.y, pos.z],
                    op,
                });
            }
        }
        for action in self.local.staged.drain(..) {
            game.queue_action(action);
        }
        let results = game.take_action_results();
        crate::agent::record_action_results(game.global_time_ms(), &results);
        for res in results {
            if let Err(e) = res.outcome {
                crate::diag::log(
                    mw_telemetry::Level::Info,
                    "voxel_ui",
                    &format!("窗口动作被拒绝：{:?} {e:?}", res.action),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_extra;
