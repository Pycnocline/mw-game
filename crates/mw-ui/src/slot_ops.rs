//! 格子操作的记录：界面照常在本地预测，同时把每个操作按发生顺序记下来，
//! 由宿主翻成动作请求（单机提交给 `mw-actions`，联机发给服务端）。
//! 记录忠实、不挑区域；哪些操作有对应的动作由宿主的翻译层决定。

use crate::slots::{Region, Target};
use crate::ui::{Screen, Ui};

/// 点选：`button` 0 左、1 右、2 双击凑堆。
pub const KIND_CLICK: u8 = 0;
/// 拖放分配到连续格段：`slot` 到 `slot2`，`button` 0 平均、1 每格一件。
pub const KIND_DRAG: u8 = 1;
/// 快速移动：`count` 是被点格里当时的件数。
pub const KIND_QUICK: u8 = 2;
/// 从光标向一格放下 `count` 件（分配到不连续格或箱格时按格记录）。
pub const KIND_PLACE: u8 = 3;
/// 数字键与快捷栏互换：`slot` 与 `slot2`。
pub const KIND_SWAP: u8 = 4;
/// 其他不经格子的变化：面板外丢出、整理、上锁、取合成成品。
pub const KIND_OTHER: u8 = 5;
/// 整理主背包（点在面板外的中键）。
pub const KIND_SORT: u8 = 6;
/// 切换主背包格的锁定（中键点格子），`slot` 是格号。
pub const KIND_LOCK: u8 = 7;
/// 创造物品栏取物：`slot` 与 `slot2` 是物品表序号的低、高 16 位，`button` 见 `PALETTE_*`。
pub const KIND_PALETTE: u8 = 9;
/// 取物的按键：左键、右键、放进背包、垃圾格、取满。
pub const PALETTE_LEFT: u8 = 0;
pub const PALETTE_RIGHT: u8 = 1;
pub const PALETTE_GIVE: u8 = 2;
pub const PALETTE_TRASH: u8 = 3;
pub const PALETTE_FILL: u8 = 4;
/// 取合成成品：`slot2` 是合成格边长（由背包界面补上），`button` 1 为 Shift 反复做。
pub const KIND_CRAFT: u8 = 10;
/// 关背包窗口：合成格与光标上的物品退回背包（宿主翻成 `GridClear`）。
pub const KIND_GRID_CLEAR: u8 = 11;
/// 把光标上的堆丢到面板外，`count` 是丢出件数。
pub const KIND_THROW: u8 = 8;

/// 一次格子操作。字段 `kind/slot/slot2/button` 与联机背包命令一一对应。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotOp {
    /// 被操作的区域。
    pub region: Region,
    /// 操作种类，见 `KIND_*`。
    pub kind: u8,
    /// 主格号。
    pub slot: u16,
    /// 副格号，拖放与互换用。
    pub slot2: u16,
    /// 按键，含义随种类。
    pub button: u8,
    /// 件数，快速移动与放下用。
    pub count: u32,
}

impl Ui {
    /// 取走打开着的背包或机器界面里自上次以来的格子操作，包含所有区域。创造页的取物与快捷栏点击也在其中。
    pub fn take_slot_ops(&mut self) -> Vec<SlotOp> {
        let mut ops = std::mem::take(&mut self.left_ops);
        ops.append(&mut self.screen_ops());
        ops
    }

    pub(crate) fn screen_ops(&mut self) -> Vec<SlotOp> {
        match &mut self.screen {
            Screen::Inventory(s) => std::mem::take(&mut s.panel.ops),
            Screen::Vault(s) => s.take_ops(),
            Screen::Machine(s) => std::mem::take(&mut s.panel.ops),
            Screen::Creative(s) => {
                let mut ops = std::mem::take(&mut s.inner.panel.ops);
                ops.append(&mut s.ops);
                ops
            }
            _ => Vec::new(),
        }
    }
}

pub(crate) fn record_palette(ops: &mut Vec<SlotOp>, item: u32, button: u8) {
    let at = Target {
        region: Region::Player,
        index: (item & 0xffff) as usize,
    };
    record_n(ops, at, KIND_PALETTE, (item >> 16) as u16, button, 0);
}

pub(crate) fn record(ops: &mut Vec<SlotOp>, t: Target, kind: u8, slot2: u16, button: u8) {
    record_n(ops, t, kind, slot2, button, 0);
}

pub(crate) fn record_n(
    ops: &mut Vec<SlotOp>,
    t: Target,
    kind: u8,
    slot2: u16,
    button: u8,
    count: u32,
) {
    ops.push(SlotOp {
        region: t.region,
        kind,
        slot: u16::try_from(t.index).unwrap_or(u16::MAX),
        slot2,
        button,
        count,
    });
}

/// 记一个不对应具体格子的变化。
#[cfg(test)]
pub(crate) fn record_other(ops: &mut Vec<SlotOp>, region: Region) {
    record_n(ops, Target { region, index: 0 }, KIND_OTHER, 0, 0, 0);
}

/// 拖放分配：连续格段记一条区间，其余按格记放下的件数。`placed` 是各格实际放入的件数。
pub(crate) fn record_drag(
    ops: &mut Vec<SlotOp>,
    region: Region,
    cells: &[usize],
    right: bool,
    placed: &[(usize, u32)],
) {
    let contiguous = cells.windows(2).all(|w| w[1] == w[0] + 1);
    if let (true, Some(&first), Some(&last), Region::Player) =
        (contiguous, cells.first(), cells.last(), region)
    {
        let at = Target {
            region,
            index: first,
        };
        record(
            ops,
            at,
            KIND_DRAG,
            u16::try_from(last).unwrap_or(u16::MAX),
            u8::from(right),
        );
        return;
    }
    for &(index, n) in placed.iter().filter(|(_, n)| *n > 0) {
        record_n(ops, Target { region, index }, KIND_PLACE, 0, 0, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(region: Region, index: usize) -> Target {
        Target { region, index }
    }

    #[test]
    fn contiguous_player_drags_are_ranges_and_other_drags_are_per_cell_places() {
        let mut ops = Vec::new();
        record_drag(
            &mut ops,
            Region::Player,
            &[2, 3, 4],
            true,
            &[(2, 1), (3, 1), (4, 1)],
        );
        record_drag(&mut ops, Region::Machine, &[0, 1], false, &[(0, 4), (1, 3)]);
        record_drag(&mut ops, Region::Player, &[2, 4], false, &[(2, 5), (4, 0)]);
        assert_eq!(ops.len(), 4);
        assert_eq!(
            (ops[0].kind, ops[0].slot, ops[0].slot2, ops[0].button),
            (KIND_DRAG, 2, 4, 1)
        );
        assert_eq!(
            (ops[1].region, ops[1].kind, ops[1].slot, ops[1].count),
            (Region::Machine, KIND_PLACE, 0, 4)
        );
        assert_eq!((ops[2].slot, ops[2].count), (1, 3));
        assert_eq!(
            (ops[3].region, ops[3].kind, ops[3].slot, ops[3].count),
            (Region::Player, KIND_PLACE, 2, 5)
        );
    }

    #[test]
    fn every_region_is_recorded_faithfully() {
        let mut ops = Vec::new();
        record(&mut ops, at(Region::Grid, 3), KIND_CLICK, 0, 1);
        record_n(&mut ops, at(Region::Machine, 5), KIND_QUICK, 0, 0, 12);
        record_other(&mut ops, Region::Player);
        assert_eq!(ops[0].region, Region::Grid);
        assert_eq!((ops[1].kind, ops[1].count), (KIND_QUICK, 12));
        assert_eq!(ops[2].kind, KIND_OTHER);
    }
}
