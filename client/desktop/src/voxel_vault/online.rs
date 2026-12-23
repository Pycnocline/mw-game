//! 联机终端页：内容来自服务端，取出和存入只发命令，背包以服务端回来的为准。

mod order;
mod pages;

use super::{filter, rows};
use crate::voxel_ui::VoxelUi;
use mw_items::{ItemId, ItemStack};
use mw_net::{PlanAsk, TerminalView, VaultOp, MAX_MOVE_QTY, VAULT_CURSOR};
use mw_play::{VaultFilter, VoxelGame};
use mw_ui::{Screen, UiAction};
use mw_world::BlockPos;

/// 联机终端页的状态。
#[derive(Default)]
pub(crate) struct OnlineTerminal {
    /// 右键了终端，还没向服务端问。
    request: Option<BlockPos>,
    /// 换过液体的导出口。
    port: Option<BlockPos>,
    /// 刚才点导出口时手上拿着东西。
    asked: bool,
    /// 正开着的终端：位置、查询条件、最近一次内容。
    open: Option<(BlockPos, VaultFilter, TerminalView)>,
    /// 等着发给服务端的操作。
    ops: Vec<([i32; 3], VaultOp)>,
    /// 等着服务端算的下单计划。
    plan: Option<PlanAsk>,
    /// 要尽快再问一次。
    refresh: bool,
    /// 编码终端上最近一次的状态。
    pattern: mw_ui::PatternStatus,
}

impl OnlineTerminal {
    pub(super) fn ask(&mut self, pos: BlockPos) {
        self.request = Some(pos);
    }

    /// 右键导出口：空手换液体，拿着东西指定或取消那种物品；随后查一次现状。
    pub(super) fn use_port(&mut self, pos: BlockPos, item: Option<String>) {
        let asked = item.is_some();
        let op = VaultOp::Gear(match item {
            Some(item) => mw_net::GearOp::PortItem { item },
            None => mw_net::GearOp::PortFluid,
        });
        self.ops.push(([pos.x, pos.y, pos.z], op));
        self.port = Some(pos);
        self.asked = asked;
    }

    /// 问一次单品巨库的现状；`toggle` 时先切换超量销毁。
    pub(super) fn bulk_look(&mut self, pos: BlockPos, toggle: bool) {
        if toggle {
            let op = VaultOp::Gear(mw_net::GearOp::BulkVoid);
            self.ops.push(([pos.x, pos.y, pos.z], op));
        }
        self.port = Some(pos);
    }

    pub(super) fn bulk_lock(&mut self, pos: BlockPos, item: Option<String>) {
        let op = VaultOp::Gear(mw_net::GearOp::BulkLock { item });
        self.ops.push(([pos.x, pos.y, pos.z], op));
    }
}

impl VoxelUi {
    /// 排一条存入命令；带附加数据的物品网络不收，服务端也会拒绝。
    fn store_online(
        &mut self,
        game: &VoxelGame,
        at: [i32; 3],
        slot: u16,
        stack: Option<ItemStack>,
        most: u32,
    ) {
        let Some(stack) = stack.filter(|s| s.data.is_none()) else {
            return;
        };
        let op = VaultOp::Put {
            slot,
            item: game.items().get(stack.item).key.clone(),
            qty: stack.count.min(most).min(MAX_MOVE_QTY),
        };
        self.online_terminal.ops.push((at, op));
    }
}

fn all() -> VaultFilter {
    VaultFilter {
        items: true,
        fluids: true,
        ..VaultFilter::default()
    }
}

fn shown(game: &VoxelGame, view: &TerminalView, f: &VaultFilter) -> Vec<mw_ui::VaultRow> {
    let lines = view
        .lines
        .iter()
        .map(|l| (l.key.as_str(), l.fluid, l.count, l.craftable));
    rows(game.online_vault_lines(lines, f))
}

impl VoxelUi {
    /// 本帧要向服务端问的终端。
    pub(crate) fn take_vault_request(&mut self) -> Option<BlockPos> {
        self.online_terminal.request.take()
    }

    /// 换过液体、等命令落定后要问一次的导出口。
    pub(crate) fn port_asked(&self) -> bool {
        self.online_terminal.asked
    }

    pub(crate) fn take_port_query(&mut self) -> Option<BlockPos> {
        self.online_terminal.port.take()
    }

    /// 本帧要发的操作。
    pub(crate) fn take_vault_ops(&mut self) -> Vec<([i32; 3], VaultOp)> {
        std::mem::take(&mut self.online_terminal.ops)
    }

    /// 查询要带的计划请求。
    pub(crate) fn online_plan_ask(&self) -> Option<PlanAsk> {
        self.online_terminal.plan.clone()
    }

    /// 本帧是否要立刻再问一次。
    pub(crate) fn take_vault_refresh(&mut self) -> bool {
        std::mem::take(&mut self.online_terminal.refresh)
    }

    /// 正开着的联机终端（含它的下单窗口）；页面已经关掉就清掉状态。
    pub(crate) fn online_vault_pos(&mut self) -> Option<BlockPos> {
        if !matches!(
            self.ui.ui.screen,
            Screen::Vault(_)
                | Screen::Order(_)
                | Screen::Drive(_)
                | Screen::Pattern(_)
                | Screen::Providers(_)
                | Screen::Cabinet(_)
        ) {
            self.online_terminal.open = None;
            self.online_terminal.plan = None;
        }
        self.online_terminal.open.as_ref().map(|o| o.0)
    }

    /// 服务端内容到了。`open` 为真时开窗；`view` 为空表示那里不是能用的终端。
    pub(crate) fn adopt_remote_vault(
        &mut self,
        game: &VoxelGame,
        pos: BlockPos,
        view: Option<TerminalView>,
        open: bool,
    ) {
        let current = self.online_vault_pos();
        if !open && current != Some(pos) {
            return;
        }
        let Some(view) = view else {
            if current == Some(pos) {
                self.online_terminal.open = None;
                self.ui.ui.close();
                self.ui.notify(UiAction::Closed);
            }
            return;
        };
        if open && view.page.is_some() {
            self.open_remote_page(game, &view);
            self.online_terminal.open = Some((pos, all(), view));
            self.ui.notify(UiAction::Opened);
        } else if open {
            let f = all();
            let capacity = self.ui.player().inv.len();
            self.ui.ui.open_vault(shown(game, &view, &f), capacity);
            self.ui.ui.set_vault_disks(super::disk_bar(view.disks));
            self.online_terminal.open = Some((pos, f, view));
            self.ui.notify(UiAction::Opened);
        } else if let Some((_, f, old)) = self.online_terminal.open.as_mut() {
            self.ui.ui.set_vault_rows(shown(game, &view, f));
            self.ui.ui.set_vault_disks(super::disk_bar(view.disks));
            *old = view;
            self.update_remote_page(game);
            self.show_remote_order(game);
        }
    }

    /// 联机终端页上的动作。返回是否处理过。
    pub(super) fn online_vault_action(&mut self, game: &VoxelGame, action: &UiAction) -> bool {
        let Some(pos) = self.online_vault_pos() else {
            return false;
        };
        let at = [pos.x, pos.y, pos.z];
        if self.online_page_action(game, at, action) {
            return true;
        }
        match action {
            UiAction::VaultQuery(q) => {
                if let Some((_, f, view)) = self.online_terminal.open.as_mut() {
                    *f = filter(q);
                    self.ui.ui.set_vault_rows(shown(game, view, f));
                }
            }
            UiAction::VaultTake {
                fluid: false,
                key,
                amount,
            } => {
                let def = game.items().get(ItemId(*key));
                let most = u64::from(def.max_stack.min(MAX_MOVE_QTY));
                let qty = (*amount).min(most) as u32;
                if qty > 0 {
                    let item = def.key.clone();
                    self.online_terminal
                        .ops
                        .push((at, VaultOp::Take { item, qty }));
                }
            }
            UiAction::VaultPut { slot } => {
                let stack = self.ui.with_survival(|s| s.inv.inv.get(*slot));
                self.store_online(game, at, *slot as u16, stack, u32::MAX);
            }
            UiAction::VaultPutCursor { one } => {
                let held = self.ui.with_survival(|s| s.inv.cursor.0);
                let most = if *one { 1 } else { u32::MAX };
                self.store_online(game, at, VAULT_CURSOR, held, most);
            }
            _ => self.online_order_action(game, at, action),
        }
        true
    }
}

#[cfg(test)]
mod tests;
