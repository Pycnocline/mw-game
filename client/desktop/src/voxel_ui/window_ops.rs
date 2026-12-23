//! 窗口里的格子操作翻成动作请求。单机与联机共用这一份：宿主各自决定把动作提交给本地
//! `mw-actions` 还是编码成命令发给服务端。
//!
//! 界面照常在本地预测，同时记下每个操作（见 `mw_ui::slot_ops`）。这里只翻有对应动作的
//! 那部分：玩家主背包格的点选、双击凑堆、连续拖放、快速移动，以及箱子窗口里箱格的
//! 点选、按格放下与快速取出，以及箱子窗口里把整格背包物品快速移进箱子。只要有一个操作没有
//! 对应动作（合成格、升级槽、背部槽、数字键互换、熔炉窗口
//! 里整格移进去……），整批返回
//! `None`，宿主按原来的直接写路径处理，不会只执行一半。

use mw_play::{Action, ContainerOp, InvOp, FROM_CURSOR};
use mw_ui::slot_ops::{
    SlotOp, KIND_CLICK, KIND_CRAFT, KIND_DRAG, KIND_GRID_CLEAR, KIND_LOCK, KIND_PALETTE,
    KIND_PLACE, KIND_QUICK, KIND_SORT, KIND_THROW,
};
use mw_ui::slots::Region;

/// 记录来自哪种窗口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// 背包窗口。
    Inventory,
    /// 箱子或熔炉窗口，参数是容器方块坐标。
    Container([i32; 3]),
    /// 联机机器窗口：机器一侧的变化由窗口自己翻成工厂命令，背包一侧照常；
    /// 整格移进机器也由那边按差额处理，所以这里不翻。
    #[cfg(feature = "factory")]
    Machine,
    /// 熔炉窗口：整格移进去要按各格的角色挑格，动作表达不了，所以不翻译。
    Furnace([i32; 3]),
}

impl super::VoxelUi {
    /// 打开着的箱子或熔炉窗口对应的方块坐标。
    pub(super) fn container_pos(&self) -> Option<mw_world::BlockPos> {
        self.chest
            .or(self.furnace)
            .filter(|_| self.ui.machine_open())
    }

    /// 当前窗口的种类，翻译格子操作时用。箱子窗口开着就按箱子窗口算。
    pub fn window(&self) -> Window {
        #[cfg(feature = "factory")]
        if self.open_machine_pos().is_some() {
            return Window::Machine;
        }
        match self.container_pos() {
            Some(pos) if self.chest.is_none() => Window::Furnace([pos.x, pos.y, pos.z]),
            Some(pos) => Window::Container([pos.x, pos.y, pos.z]),
            None => Window::Inventory,
        }
    }
}

/// `Inv` 操作种类：点选、拖放、快速移动。
const INV_CLICK: u8 = 0;
const INV_DRAG: u8 = 1;
const INV_QUICK: u8 = 2;

/// 副手、收纳包、升级槽、背部槽的点选，`slot2` 选区：0 副手、1 收纳包、2 升级槽、3 背部槽、6 饰品槽、7 护甲槽；按键 2 是整堆移进主背包。
const INV_SECTION: u8 = 4;
const SECTION_OFF: u16 = 0;
const SECTION_PACK: u16 = 1;
const SECTION_UPGRADE: u16 = 2;
const SECTION_BACK: u16 = 3;
const SECTION_GRID: u16 = 4;
const SECTION_QUICK: u8 = 2;
/// 整理主背包、切换锁定。
const INV_SORT: u8 = 5;
const INV_LOCK: u8 = 6;
/// 关窗：合成格与光标上的物品退回背包。
const INV_GRID_CLEAR: u8 = 7;
/// 从光标向一格放下若干件；`SECTION_MAIN` 是主背包。
const INV_PLACE: u8 = 8;
const SECTION_MAIN: u16 = 5;
const SECTION_TRINKET: u16 = 6;
const SECTION_ARMOR: u16 = 7;

/// 箱包互转种类：取出整份、左键点选、右键点选、从光标放下。
const BOX_TAKE: u8 = 0;
const BOX_LEFT: u8 = 2;
const BOX_RIGHT: u8 = 3;
const BOX_PLACE: u8 = 4;
/// 整格移进箱子，`slot` 是主背包格。
const BOX_QUICK_IN: u8 = 5;

fn inv(kind: u8, op: &SlotOp, slot2: u16, button: u8) -> Action {
    Action::Inv(InvOp {
        kind,
        slot: op.slot,
        slot2,
        button,
    })
}

/// 从光标向一格放下 `count` 件；件数超过一个字节的整批走直接路径。
fn place(op: &SlotOp, section: u16) -> Option<Action> {
    let n = u8::try_from(op.count).ok().filter(|&n| n > 0)?;
    Some(inv(INV_PLACE, op, section, n))
}

fn translate_one(op: &SlotOp, window: Window) -> Option<Action> {
    match (op.region, window) {
        (Region::Player, _) => match op.kind {
            KIND_CLICK => Some(inv(INV_CLICK, op, 0, op.button)),
            KIND_SORT => Some(inv(INV_SORT, op, 0, 0)),
            KIND_PALETTE => Some(Action::Palette {
                item: u32::from(op.slot) | (u32::from(op.slot2) << 16),
                button: op.button,
            }),
            // 方向由提交时按当前视线补上。
            KIND_THROW if op.count > 0 => Some(Action::Throw {
                from: FROM_CURSOR,
                count: op.count,
                aim: [0, 0],
            }),
            KIND_LOCK => Some(inv(INV_LOCK, op, 0, 0)),
            KIND_PLACE => place(op, SECTION_MAIN),
            KIND_DRAG => Some(inv(INV_DRAG, op, op.slot2, op.button)),
            KIND_QUICK => match window {
                Window::Inventory => Some(inv(INV_QUICK, op, 0, 0)),
                Window::Container(pos) if op.count > 0 => Some(Action::Container {
                    pos,
                    op: ContainerOp {
                        kind: BOX_QUICK_IN,
                        slot: op.slot,
                        count: op.count,
                    },
                }),
                _ => None,
            },
            _ => None,
        },
        (Region::Grid, _) if op.kind == KIND_GRID_CLEAR => Some(inv(INV_GRID_CLEAR, op, 0, 0)),
        (Region::Result, _) if op.kind == KIND_CRAFT => Some(Action::Craft {
            dim: u8::try_from(op.slot2).ok()?,
            mode: op.button.min(1),
        }),
        (
            Region::Off
            | Region::Pack
            | Region::Upgrade
            | Region::Back
            | Region::Trinket
            | Region::Armor
            | Region::Grid,
            _,
        ) => {
            let section = match op.region {
                Region::Off => SECTION_OFF,
                Region::Pack => SECTION_PACK,
                Region::Upgrade => SECTION_UPGRADE,
                Region::Back => SECTION_BACK,
                Region::Trinket => SECTION_TRINKET,
                Region::Armor => SECTION_ARMOR,
                _ => SECTION_GRID,
            };
            match op.kind {
                KIND_CLICK if op.button <= 1 => Some(inv(INV_SECTION, op, section, op.button)),
                KIND_QUICK => Some(inv(INV_SECTION, op, section, SECTION_QUICK)),
                KIND_PLACE if !matches!(op.region, Region::Trinket | Region::Armor) => {
                    place(op, section)
                }
                _ => None,
            }
        }
        (Region::Machine, Window::Container(pos) | Window::Furnace(pos)) => {
            let boxed = |kind: u8, count: u32| Action::Container {
                pos,
                op: ContainerOp {
                    kind,
                    slot: op.slot,
                    count,
                },
            };
            match op.kind {
                KIND_CLICK if op.button == 0 => Some(boxed(BOX_LEFT, 0)),
                KIND_CLICK if op.button == 1 => Some(boxed(BOX_RIGHT, 0)),
                KIND_PLACE if op.count > 0 => Some(boxed(BOX_PLACE, op.count)),
                KIND_QUICK if op.count > 0 => Some(boxed(BOX_TAKE, op.count)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// 翻译一批记录。全部能翻才返回动作序列，否则 `None`。
pub(super) fn translate(ops: &[SlotOp], window: Window) -> Option<Vec<Action>> {
    ops.iter().map(|op| translate_one(op, window)).collect()
}

/// 逐条翻译，翻不了的跳过。联机用：服务端只收有对应命令的那部分，其余由服务端背包快照纠正。
pub fn translate_each(ops: &[SlotOp], window: Window) -> Vec<Action> {
    ops.iter()
        .filter_map(|op| translate_one(op, window))
        .collect()
}

#[cfg(test)]
mod tests;
