//! 主背包格子操作的记录，供联机客户端转成服务端背包命令。

use crate::slots::{Region, Target};
use crate::ui::{Screen, Ui};

/// 玩家主背包上的一次格子操作，字段与联机背包命令的 `kind/slot/slot2/button` 一一对应。
/// 联机客户端取走这些记录发给服务端；单机无人取走时由所属界面清空。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotOp {
    /// 0 点选、1 拖放、2 快速移动。
    pub kind: u8,
    /// 主格号。
    pub slot: u16,
    /// 副格号，仅拖放用。
    pub slot2: u16,
    /// 点选：0 左、1 右、2 双击凑堆。拖放：0 平均、1 每格一件。
    pub button: u8,
}

impl Ui {
    /// 取走打开着的背包或机器界面里自上次以来对主背包做的操作。创造物品栏不产生记录。
    pub fn take_slot_ops(&mut self) -> Vec<SlotOp> {
        match &mut self.screen {
            Screen::Inventory(s) => std::mem::take(&mut s.panel.ops),
            Screen::Machine(s) => std::mem::take(&mut s.panel.ops),
            _ => Vec::new(),
        }
    }
}

/// 只记玩家主背包区域，其余区域（合成格、升级槽等）服务端没有对应命令。
pub(crate) fn record(ops: &mut Vec<SlotOp>, t: Target, kind: u8, slot2: u16, button: u8) {
    if t.region != Region::Player {
        return;
    }
    if let Ok(slot) = u16::try_from(t.index) {
        ops.push(SlotOp {
            kind,
            slot,
            slot2,
            button,
        });
    }
}

pub(crate) fn record_quick(ops: &mut Vec<SlotOp>, t: Target) {
    record(ops, t, 2, 0, 0);
}

/// 线上的拖放只能表达连续格段；不连续的分配只留在本地，由服务端快照纠正。
pub(crate) fn record_drag(ops: &mut Vec<SlotOp>, region: Region, cells: &[usize], right: bool) {
    let contiguous = cells.windows(2).all(|w| w[1] == w[0] + 1);
    if let (true, Some(&first), Some(&last)) = (contiguous, cells.first(), cells.last()) {
        let at = Target {
            region,
            index: first,
        };
        record(
            ops,
            at,
            1,
            u16::try_from(last).unwrap_or(u16::MAX),
            u8::from(right),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(index: usize) -> Target {
        Target {
            region: Region::Player,
            index,
        }
    }

    #[test]
    fn only_player_region_and_contiguous_drags_are_recorded() {
        let mut ops = Vec::new();
        record(&mut ops, player(3), 0, 0, 1);
        record_quick(&mut ops, player(4));
        record(
            &mut ops,
            Target {
                region: Region::Grid,
                index: 0,
            },
            0,
            0,
            0,
        );
        record_drag(&mut ops, Region::Player, &[2, 3, 4], true);
        record_drag(&mut ops, Region::Player, &[2, 4], false);
        record_drag(&mut ops, Region::Grid, &[0, 1], false);
        assert_eq!(
            ops,
            [
                SlotOp {
                    kind: 0,
                    slot: 3,
                    slot2: 0,
                    button: 1
                },
                SlotOp {
                    kind: 2,
                    slot: 4,
                    slot2: 0,
                    button: 0
                },
                SlotOp {
                    kind: 1,
                    slot: 2,
                    slot2: 4,
                    button: 1
                },
            ]
        );
    }
}
