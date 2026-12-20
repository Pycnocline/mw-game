//! 窗口里的格子操作翻成动作请求。单机与联机共用这一份：宿主各自决定把动作提交给本地
//! `mw-actions` 还是编码成命令发给服务端。
//!
//! 界面照常在本地预测，同时记下每个操作（见 `mw_ui::slot_ops`）。这里只翻有对应动作的
//! 那部分：玩家主背包格的点选、双击凑堆、连续拖放、快速移动，以及箱子窗口里箱格的
//! 点选、按格放下与快速取出，以及箱子窗口里把整格背包物品快速移进箱子。只要有一个操作没有
//! 对应动作（合成格、升级槽、背部槽、整理、上锁、面板外丢出、数字键互换、熔炉窗口
//! 里整格移进去……），整批返回
//! `None`，宿主按原来的直接写路径处理，不会只执行一半。

use mw_play::{Action, ContainerOp, InvOp};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_DRAG, KIND_PLACE, KIND_QUICK};
use mw_ui::slots::Region;

/// 记录来自哪种窗口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// 背包窗口。
    Inventory,
    /// 箱子或熔炉窗口，参数是容器方块坐标。
    Container([i32; 3]),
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

/// 副手格与收纳包格的点选，`slot2` 选区：0 副手、1 收纳包；按键 2 是整堆移进主背包。
const INV_SECTION: u8 = 4;
const SECTION_OFF: u16 = 0;
const SECTION_PACK: u16 = 1;
const SECTION_QUICK: u8 = 2;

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

fn translate_one(op: &SlotOp, window: Window) -> Option<Action> {
    match (op.region, window) {
        (Region::Player, _) => match op.kind {
            KIND_CLICK => Some(inv(INV_CLICK, op, 0, op.button)),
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
        (Region::Off | Region::Pack, _) => {
            let section = if op.region == Region::Off {
                SECTION_OFF
            } else {
                SECTION_PACK
            };
            match op.kind {
                KIND_CLICK if op.button <= 1 => Some(inv(INV_SECTION, op, section, op.button)),
                KIND_QUICK => Some(inv(INV_SECTION, op, section, SECTION_QUICK)),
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
mod tests {
    use super::*;
    use mw_ui::slot_ops::{KIND_OTHER, KIND_SWAP};

    fn op(region: Region, kind: u8, slot: u16, button: u8, count: u32) -> SlotOp {
        SlotOp {
            region,
            kind,
            slot,
            slot2: 0,
            button,
            count,
        }
    }

    const POS: [i32; 3] = [4, 70, -2];

    #[test]
    fn player_clicks_drags_and_quick_moves_become_inv_actions() {
        let mut drag = op(Region::Player, KIND_DRAG, 2, 1, 0);
        drag.slot2 = 6;
        let ops = [
            op(Region::Player, KIND_CLICK, 3, 1, 0),
            drag,
            op(Region::Player, KIND_QUICK, 4, 0, 9),
        ];
        let got = translate(&ops, Window::Inventory).unwrap();
        assert_eq!(
            got,
            [
                Action::Inv(InvOp {
                    kind: 0,
                    slot: 3,
                    slot2: 0,
                    button: 1
                }),
                Action::Inv(InvOp {
                    kind: 1,
                    slot: 2,
                    slot2: 6,
                    button: 1
                }),
                Action::Inv(InvOp {
                    kind: 2,
                    slot: 4,
                    slot2: 0,
                    button: 0
                }),
            ]
        );
    }

    #[test]
    fn chest_slots_become_container_actions() {
        let ops = [
            op(Region::Machine, KIND_CLICK, 5, 0, 0),
            op(Region::Machine, KIND_CLICK, 5, 1, 0),
            op(Region::Machine, KIND_PLACE, 6, 0, 4),
            op(Region::Machine, KIND_QUICK, 7, 0, 12),
            op(Region::Player, KIND_CLICK, 1, 0, 0),
        ];
        let got = translate(&ops, Window::Container(POS)).unwrap();
        let boxed = |kind, slot, count| Action::Container {
            pos: POS,
            op: ContainerOp { kind, slot, count },
        };
        assert_eq!(got[0], boxed(2, 5, 0));
        assert_eq!(got[1], boxed(3, 5, 0));
        assert_eq!(got[2], boxed(4, 6, 4));
        assert_eq!(got[3], boxed(0, 7, 12));
        assert!(matches!(got[4], Action::Inv(_)));
    }

    #[test]
    fn one_untranslatable_operation_makes_the_whole_batch_direct() {
        for bad in [
            op(Region::Grid, KIND_CLICK, 0, 0, 0),
            op(Region::Upgrade, KIND_CLICK, 0, 0, 0),
            op(Region::Player, KIND_SWAP, 1, 0, 0),
            op(Region::Player, KIND_OTHER, 0, 0, 0),
            op(Region::Player, KIND_PLACE, 3, 0, 2),
            op(Region::Result, KIND_CLICK, 0, 0, 0),
        ] {
            let ops = [op(Region::Player, KIND_CLICK, 3, 0, 0), bad];
            assert_eq!(translate(&ops, Window::Inventory), None, "{bad:?}");
        }
        // 熔炉窗口里整格移进去要按各格的角色挑格，箱格双击凑堆也表达不了。
        let quick_in = [op(Region::Player, KIND_QUICK, 3, 0, 5)];
        assert_eq!(translate(&quick_in, Window::Furnace(POS)), None);
        let collect = [op(Region::Machine, KIND_CLICK, 3, 2, 0)];
        assert_eq!(translate(&collect, Window::Container(POS)), None);
        // 箱子窗口的记录放到背包窗口里翻，箱格没有去处。
        let chest_op = [op(Region::Machine, KIND_CLICK, 3, 0, 0)];
        assert_eq!(translate(&chest_op, Window::Inventory), None);
    }

    #[test]
    fn quick_moving_a_slot_into_a_chest_becomes_a_container_action() {
        let ops = [op(Region::Player, KIND_QUICK, 3, 0, 5)];
        let got = translate(&ops, Window::Container(POS)).unwrap();
        assert_eq!(
            got,
            [Action::Container {
                pos: POS,
                op: ContainerOp {
                    kind: 5,
                    slot: 3,
                    count: 5
                }
            }]
        );
        let empty = [op(Region::Player, KIND_QUICK, 3, 0, 0)];
        assert_eq!(translate(&empty, Window::Container(POS)), None);
    }

    #[test]
    fn offhand_and_pack_clicks_become_section_actions() {
        let ops = [
            op(Region::Off, KIND_CLICK, 0, 1, 0),
            op(Region::Pack, KIND_QUICK, 4, 0, 3),
        ];
        let got = translate(&ops, Window::Inventory).unwrap();
        let sec = |slot, slot2, button| {
            Action::Inv(InvOp {
                kind: 4,
                slot,
                slot2,
                button,
            })
        };
        assert_eq!(got, [sec(0, 0, 1), sec(4, 1, 2)]);
        let drag = [op(Region::Off, KIND_PLACE, 0, 0, 2)];
        assert_eq!(translate(&drag, Window::Inventory), None);
    }

    #[test]
    fn an_empty_batch_translates_to_nothing() {
        assert_eq!(translate(&[], Window::Inventory), Some(Vec::new()));
    }
}
