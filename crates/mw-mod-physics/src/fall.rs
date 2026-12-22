//! 重力方块与需支撑方块的待查队列，规则移植自 `mw_world::gravity` 与 `mw_world::support`。
//!
//! 两个队列都按 y 从低到高处理，一根沙柱自下而上依次落下，一根竖着的植物自下而上依次掉落。

use crate::cells::{arr, Cells, Pos};
use mw_world::support::supports;
use mw_world::{support_face, BlockId, BlockPos, Face, AIR};
use std::collections::BTreeSet;

/// 队列键：`(y, x, z)`。
type Key = (i32, i32, i32);

fn key(p: BlockPos) -> Key {
    (p.y, p.x, p.z)
}

pub(crate) fn key_of(p: Pos) -> Key {
    (p[1], p[0], p[2])
}

pub(crate) fn pos_of(k: Key) -> Pos {
    [k.1, k.0, k.2]
}

fn at(k: Key) -> BlockPos {
    BlockPos::new(k.1, k.0, k.2)
}

/// 一个下落步的结果。
#[derive(Default)]
pub(crate) struct FallOut {
    /// 本步改变的格子。
    pub(crate) changed: Vec<BlockPos>,
    /// 碎掉或掉落的方块，原位置已写成空气，由宿主换成物品。
    pub(crate) broke: Vec<(Pos, BlockId)>,
}

/// 待查格。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FallQueue {
    pub(crate) gravity: BTreeSet<Key>,
    pub(crate) support: BTreeSet<Key>,
}

impl FallQueue {
    /// 某格变了：它自己和上面一格要查重力，它自己和周围六格要查支撑。
    pub(crate) fn notice(&mut self, pos: BlockPos) {
        self.notice_gravity(pos);
        self.notice_support(pos);
    }

    fn notice_gravity(&mut self, pos: BlockPos) {
        self.gravity.insert(key(pos));
        self.gravity.insert(key(pos.offset([0, 1, 0])));
    }

    fn notice_support(&mut self, pos: BlockPos) {
        self.support.insert(key(pos));
        for f in Face::ALL {
            self.support.insert(key(pos.neighbor(f)));
        }
    }

    /// 一个下落步：先查至多 `gravity` 个重力格，再查至多 `support` 个支撑格。
    pub(crate) fn step(&mut self, cells: &mut Cells, gravity: usize, support: usize) -> FallOut {
        let mut out = FallOut::default();
        self.step_gravity(cells, gravity, &mut out);
        self.step_support(cells, support, &mut out);
        out
    }

    fn step_gravity(&mut self, cells: &mut Cells, budget: usize, out: &mut FallOut) {
        let reg = cells.reg();
        for _ in 0..budget {
            let Some(k) = self.gravity.pop_first() else {
                break;
            };
            let pos = at(k);
            let Some(block) = cells
                .block(pos)
                .filter(|&b| reg.def(b).is_some_and(|d| d.falling))
            else {
                continue;
            };
            let below = pos.offset([0, -1, 0]);
            let Some(under) = cells.block(below) else {
                continue;
            };
            if under == AIR || reg.is_liquid(under) {
                cells.set(below, block);
                cells.set(pos, AIR);
                out.changed.extend([pos, below]);
                self.notice_gravity(pos);
                self.notice_gravity(below);
            } else if !supports(reg, under) {
                cells.set(pos, AIR);
                out.changed.push(pos);
                out.broke.push((arr(pos), block));
                self.notice_gravity(pos);
            }
        }
    }

    fn step_support(&mut self, cells: &mut Cells, budget: usize, out: &mut FallOut) {
        let reg = cells.reg();
        for _ in 0..budget {
            let Some(k) = self.support.pop_first() else {
                break;
            };
            let pos = at(k);
            let Some(block) = cells
                .block(pos)
                .filter(|&b| reg.def(b).is_some_and(|d| d.needs_support))
            else {
                continue;
            };
            let Some(under) = cells.block(pos.neighbor(support_face(reg, block))) else {
                continue;
            };
            if !supports(reg, under) {
                cells.set(pos, reg.submerged_in(block).unwrap_or(AIR));
                out.changed.push(pos);
                out.broke.push((arr(pos), block));
                self.notice_support(pos);
            }
        }
    }
}
