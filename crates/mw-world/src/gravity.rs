//! 重力方块：沙、砂砾这类方块下方没有支撑时逐格下落。
//!
//! 只依赖世界和方块属性，不认识任何具体方块。用法：
//! 1. 每帧把 [`World::drain_events`] 取出的事件交给 [`Gravity::observe`]，
//!    它只记下“这一格和它上面一格要重新检查”；
//! 2. 按固定节拍调用 [`Gravity::step`]，每次最多处理 `budget` 个待查格，
//!    下落一格算一步，所以下落速度由调用节拍决定；
//! 3. 返回的 [`Fall`] 说明发生了什么，调用方据此播放效果或给掉落物。
//!
//! 下落规则：下方是空气或液体，就移到下方一格（液体被挤走）；下方是非整格的实心方块
//! （火把、半砖、植物）时，下落的方块碎成物品，由调用方决定掉在哪里；
//! 其余情况（整格实心方块、未加载的区块）原地不动。

use mw_coord::Coord;
use std::collections::BTreeSet;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::BlockPos;
use crate::state::Shape;
use crate::world::{BlockAccess, World, WorldEvent};

/// 一次检查的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fall {
    /// 方块从 `from` 落到了 `to`。
    Moved {
        /// 原位置。
        from: BlockPos,
        /// 落到的新位置。
        to: BlockPos,
        /// 落下的方块编号。
        block: BlockId,
    },
    /// 方块落到非整格方块上碎了，原位置已清成空气；调用方给出对应的物品。
    Broke {
        /// 被清成空气的位置。
        at: BlockPos,
        /// 碎掉的方块编号。
        block: BlockId,
    },
}

/// 待检查的格子。按 y 从低到高处理，本步产生的待查格在步末并回，
/// 所以每个重力方块每步最多落一格，一整根沙柱会一起逐格落下，不会互相卡住。
#[derive(Default, Debug)]
pub struct Gravity {
    pending: BTreeSet<(Coord, Coord, Coord)>,
}

fn key(p: BlockPos) -> (Coord, Coord, Coord) {
    (p.y, p.x, p.z)
}

fn at(k: (Coord, Coord, Coord)) -> BlockPos {
    BlockPos::new(k.1, k.0, k.2)
}

/// 整格实心：能托住重力方块。
fn supports(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.def(id)
        .is_some_and(|d| d.solid && matches!(d.shape, Shape::Full))
}

impl Gravity {
    /// 创建空的待查表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 还有几格等着检查。
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// 某格的方块变了：它自己（可能是新放下的沙）和它上面一格（可能失去了支撑）要重新检查。
    pub fn notice(&mut self, pos: BlockPos) {
        self.pending.insert(key(pos));
        self.pending.insert(key(pos.offset([0, 1, 0])));
    }

    /// 吸收世界事件，只看方块变化。
    pub fn observe(&mut self, events: &[WorldEvent]) {
        for e in events {
            if let WorldEvent::BlockChanged { pos, .. } = e {
                self.notice(*pos);
            }
        }
    }

    /// 处理最多 `budget` 个待查格。本步下落或碎掉后产生的待查格在循环结束后才并回，
    /// 所以每个重力方块本步最多落一格，持续调用即可逐格落到底。
    pub fn step(&mut self, world: &mut World, reg: &dyn BlockRegistry, budget: usize) -> Vec<Fall> {
        let mut out = Vec::new();
        let mut next = BTreeSet::new();
        for _ in 0..budget {
            let Some(k) = self.pending.pop_first() else {
                break;
            };
            let pos = at(k);
            let Some(block) = world
                .block(pos)
                .filter(|&b| reg.def(b).is_some_and(|d| d.falling))
            else {
                continue;
            };
            let below = pos.offset([0, -1, 0]);
            let Some(under) = world.block(below) else {
                continue;
            };
            if under == AIR || reg.is_liquid(under) {
                world.set_block(below, block);
                world.set_block(pos, AIR);
                out.push(Fall::Moved {
                    from: pos,
                    to: below,
                    block,
                });
                next.insert(key(below));
                next.insert(key(pos.offset([0, 1, 0])));
            } else if !supports(reg, under) {
                world.set_block(pos, AIR);
                out.push(Fall::Broke { at: pos, block });
                next.insert(key(pos.offset([0, 1, 0])));
            }
        }
        // 只保留当前仍是重力方块的格子，避免空气格占用后续步的预算。
        for k in next {
            if world
                .block(at(k))
                .is_some_and(|b| reg.def(b).is_some_and(|d| d.falling))
            {
                self.pending.insert(k);
            }
        }
        out
    }
}
