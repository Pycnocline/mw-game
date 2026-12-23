//! 联机机器窗口：内容以服务端的 [`MachineWindow`] 为准，打开前先查询。
//!
//! 窗口里的格子照常在本地预测。每帧画完后，把输入格、燃料格的增加翻成放入（加燃料）命令，
//! 输出格的减少翻成取走命令，交给宿主发给服务端；命令落定后宿主重新查询并覆盖本机内容。
//! 输入格里取出的东西没有对应命令，下一次刷新会放回去。

use super::adapter::{Adapter, Shape};
use crate::voxel_ui::{title, VoxelUi};
use mw_items::{Inventory, ItemId, ItemRegistry};
use mw_machine_ui::{totals, IN_SLOTS, OUT_SLOTS};
use mw_play::{MachineWindow, VoxelGame};
use mw_ui::UiAction;
use mw_world::BlockPos;

/// 工厂窗口命令的种类编码，与线上命令（标签 18）一致：放入、加燃料、取走。
pub const KIND_INSERT: u8 = 0;
/// 给发电机加燃料。
pub const KIND_FUEL: u8 = 1;
/// 从机器输出口取走。
pub const KIND_TAKE: u8 = 2;
/// 把输入口里的物品取回背包。
pub const KIND_WITHDRAW: u8 = 4;
/// 给管件设置入口过滤或分拣名单，物品名用 `mw_play::filter_item`、`mw_play::list_item` 编码。
pub const KIND_CONFIGURE: u8 = 6;
/// 给机器指定配方，物品名用 `mw_play::recipe_item` 编码。
pub const KIND_CHOOSE: u8 = 3;

/// 窗口要发给服务端的一条命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineCmd {
    /// 机器方块坐标。
    pub pos: [i32; 3],
    /// 操作种类。
    pub kind: u8,
    /// 物品稳定名称。
    pub item: String,
    /// 件数。
    pub count: u32,
}

/// 窗口开着的那台机器。
pub(in crate::voxel_ui) struct RemoteMachine {
    pos: BlockPos,
    win: MachineWindow,
}

/// 把窗口里的现状写回内容：输入格与输出格各自合并成 (键, 件数)。
fn merged(
    items: &ItemRegistry,
    slots: &Inventory,
    range: std::ops::Range<usize>,
) -> Vec<(String, u32)> {
    totals(slots, range)
        .into_iter()
        .map(|(id, n)| (items.get(ItemId(id)).key.clone(), n))
        .collect()
}

impl MachineCmd {
    /// 命令要从背包里拿东西（放入、加燃料），发之前得先把光标上的物品收回背包。
    pub fn takes_from_bag(&self) -> bool {
        matches!(self.kind, KIND_INSERT | KIND_FUEL)
    }
}

impl VoxelUi {
    /// 联机局里右键机器只登记请求；宿主向服务端查询，内容到了再开窗。
    pub fn take_machine_request(&mut self) -> Option<BlockPos> {
        self.local.machine_request.take()
    }

    /// 取走窗口里这一帧攒下的机器命令。
    pub fn take_machine_cmds(&mut self) -> Vec<MachineCmd> {
        std::mem::take(&mut self.local.machine_cmds)
    }

    /// 正在显示的联机机器窗口的位置。
    pub fn open_machine_pos(&self) -> Option<BlockPos> {
        if let Some(pos) = self.frequency_pos() {
            return Some(pos);
        }
        self.remote_machine
            .as_ref()
            .filter(|_| self.ui.machine_open())
            .map(|m| m.pos)
            .or_else(|| self.lock.tank_pos().filter(|_| self.ui.window_open()))
            .or_else(|| self.open_site_pos())
    }

    /// 服务端窗口内容到了。`open` 为真时开窗；窗口已开着同一台机器就是刷新。内容无法解码时返回错误说明。
    pub fn adopt_remote_machine(
        &mut self,
        game: &VoxelGame,
        pos: BlockPos,
        data: &[u8],
        open: bool,
    ) -> Result<(), String> {
        let (access, data) = mw_play::LockWindow::window(data)?;
        if mw_play::PlanSheet::matches(data) {
            // 搭建清单只在开窗时画一次，和单机一样不跟着刷新。
            let sheet = mw_play::PlanSheet::decode(data)?;
            if open {
                let drawing = crate::voxel_ui::structure::layers(&sheet.cells, pos);
                self.show_plan(game, pos, &sheet, drawing, "desk.vui.structure.haul");
            }
            return Ok(());
        }
        if mw_play::FrequencyWindow::matches(data) {
            self.show_frequency(pos, mw_play::FrequencyWindow::decode(data)?, open);
            return Ok(());
        }
        if mw_play::PipeWindow::is_pipe(data) {
            // 右键的是分拣管：服务端回的是管件设置，开名单页；窗口之外的刷新不用管。
            let win = mw_play::PipeWindow::decode(data)?;
            if open {
                self.show_sorter(game, pos, &win.lines);
            }
            return Ok(());
        }
        if mw_play::TankWindow::is_tank(data) {
            // 储罐连柱按本次授权重新筛选，原已打开的窗口也要更新。
            let win = mw_play::TankWindow::decode(data)?;
            // 窗口之外的刷新不开页，也不登记授权。
            let showing = self.lock.tank_pos() == Some(pos) && self.ui.window_open();
            if open || showing {
                self.lock.open(pos, true, access);
                self.show_tank(&win, open);
            }
            return Ok(());
        }
        if mw_play::SitePage::matches(data) {
            self.adopt_site(game, pos, &mw_play::SitePage::decode(data)?, open);
            return Ok(());
        }
        let win = MachineWindow::decode(data)?;
        if open {
            let adapter = Adapter::new(self.ui.items(), &win, &title(game, pos));
            let capacity = self.ui.player().inv.len();
            self.ui.ui.open_machine(&adapter, capacity);
            self.ui.notify(UiAction::Opened);
            self.remote_machine = Some(RemoteMachine { pos, win });
        } else if let Some(m) = self.remote_machine.as_mut().filter(|m| m.pos == pos) {
            m.win = win;
        }
        Ok(())
    }

    /// 画一帧联机机器窗口。没开着返回 `None`，由调用方走别的路径。
    pub(in crate::voxel_ui) fn run_remote_machine(
        &mut self,
        game: &VoxelGame,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
    ) -> Option<egui::FullOutput> {
        let machine = self.remote_machine.as_ref()?;
        if !self.ui.machine_open() {
            return None;
        }
        let pos = machine.pos;
        let mut adapter = Adapter::new(self.ui.items(), &machine.win, &title(game, pos));
        let ui = &mut self.ui;
        let full = ctx.run_ui(raw.take().unwrap_or_default(), |root| {
            let c = root.ctx();
            ui.run_with(c, Some(&mut adapter));
            extra(c);
        });
        let delta = adapter.deltas();
        let items = self.ui.items();
        let key = |id: u32| items.get(ItemId(id)).key.clone();
        let at = [pos.x, pos.y, pos.z];
        let put_kind = if adapter.shape == Shape::Fuel {
            KIND_FUEL
        } else {
            KIND_INSERT
        };
        let cmds = delta
            .put
            .into_iter()
            .map(|(id, n)| (put_kind, id, n))
            .chain(delta.took.into_iter().map(|(id, n)| (KIND_TAKE, id, n)))
            .chain(
                delta
                    .withdrawn
                    .into_iter()
                    .map(|(id, n)| (KIND_WITHDRAW, id, n)),
            )
            .map(|(kind, id, count)| MachineCmd {
                pos: at,
                kind,
                item: key(id),
                count,
            });
        self.local.machine_cmds.extend(cmds);
        if let Some(choice) = adapter.chosen {
            self.local.machine_cmds.push(MachineCmd {
                pos: at,
                kind: KIND_CHOOSE,
                item: mw_play::recipe_item(choice),
                count: 1,
            });
        }
        if let Some(ml_s) = adapter.valve_set {
            self.local.machine_cmds.push(MachineCmd {
                pos: at,
                kind: KIND_CONFIGURE,
                item: mw_play::valve_item(ml_s),
                count: 1,
            });
        }
        // 本机内容跟着窗口走，下一帧的差额才从这里算起。
        if let Some(m) = self.remote_machine.as_mut() {
            if let (Some(ml_s), Some(v)) = (adapter.valve_set, m.win.valve.as_mut()) {
                v.0 = ml_s;
            }
            if let Some(choice) = adapter.chosen {
                m.win.choice = choice;
            }
            if adapter.shape == Shape::Machine {
                m.win.inputs = merged(self.ui.items(), &adapter.slots, 0..IN_SLOTS);
                m.win.outputs = merged(
                    self.ui.items(),
                    &adapter.slots,
                    IN_SLOTS..IN_SLOTS + OUT_SLOTS,
                );
            }
        }
        Some(full)
    }

    /// 机器在窗口开着时没了：关窗。
    pub fn close_remote_machine(&mut self) {
        self.remote_machine = None;
        self.ui.ui.close();
        self.ui.notify(UiAction::Closed);
    }

    /// 窗口关了就忘掉那台机器。
    pub(in crate::voxel_ui) fn forget_remote_machine(&mut self) {
        self.remote_machine = None;
    }
}
