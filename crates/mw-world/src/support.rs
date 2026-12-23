//! 需要支撑的方块：花草、灌木、作物这类方块，正下方不是整格实心方块时自己掉落成物品。
//!
//! 只依赖世界和方块属性（[`crate::BlockDef::needs_support`]），不认识任何具体方块。用法同
//! [`crate::Gravity`]：每帧把世界事件交给 [`Support::observe`]，按固定节拍调用 [`Support::step`]，
//! 返回的 [`Broke`] 说明哪个方块掉了，调用方据此给出对应的物品。
//!
//! 贴装的火把靠着墙站时，看的是它依附的那一侧（见 [`crate::mount`]）。
//!
//! 下方是未加载的区块时不判断，等区块载入后再说；下方是流体、空气、植物、半砖都算没有支撑。

use mw_coord::Coord;
use std::collections::BTreeSet;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::BlockPos;
use crate::mount::support_face;
use crate::state::Shape;
use crate::world::{BlockAccess, World, WorldEvent};

/// 一个因失去支撑而掉落的方块；原位置已清成空气（含水方块清回水）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Broke {
    /// 被清掉的位置，清成空气；含水时清回水。
    pub at: BlockPos,
    /// 掉落的方块编号。
    pub block: BlockId,
}

/// 待检查的格子。按 y 从低到高处理，一根竖着的植物会自下而上依次掉落。
#[derive(Default, Debug)]
pub struct Support {
    pending: BTreeSet<(Coord, Coord, Coord)>,
}

fn key(p: BlockPos) -> (Coord, Coord, Coord) {
    (p.y, p.x, p.z)
}

/// 整格实心：能托住需要支撑的方块。
pub fn supports(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.def(id)
        .is_some_and(|d| d.solid && matches!(d.shape, Shape::Full))
}

/// 在 `pos` 放下 `block` 是否有支撑。不需要支撑的方块总是可以；下方未加载时不能放。
pub fn can_stand(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
    block: BlockId,
) -> bool {
    if !reg.def(block).is_some_and(|d| d.needs_support) {
        return true;
    }
    world
        .block(pos.neighbor(support_face(reg, block)))
        .is_some_and(|under| supports(reg, under))
}

impl Support {
    /// 创建空的待查表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 还有几格等着检查。
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// 某格的方块变了：它自己（可能是新放下的花）和它周围六格（可能失去了支撑）要重新检查。
    pub fn notice(&mut self, pos: BlockPos) {
        self.pending.insert(key(pos));
        for f in crate::coords::Face::ALL {
            self.pending.insert(key(pos.neighbor(f)));
        }
    }

    /// 吸收世界事件，只看方块变化。
    pub fn observe(&mut self, events: &[WorldEvent]) {
        for e in events {
            if let WorldEvent::BlockChanged { pos, .. } = e {
                self.notice(*pos);
            }
        }
    }

    /// 处理最多 `budget` 个待查格，返回掉落的方块。掉落后上方一格会自动排队。
    pub fn step(
        &mut self,
        world: &mut World,
        reg: &dyn BlockRegistry,
        budget: usize,
    ) -> Vec<Broke> {
        let mut out = Vec::new();
        for _ in 0..budget {
            let Some((y, x, z)) = self.pending.pop_first() else {
                break;
            };
            let at = BlockPos::new(x, y, z);
            let Some(block) = world
                .block(at)
                .filter(|&b| reg.def(b).is_some_and(|d| d.needs_support))
            else {
                continue;
            };
            let Some(under) = world.block(at.neighbor(support_face(reg, block))) else {
                continue;
            };
            if !supports(reg, under) {
                world.set_block(at, reg.submerged_in(block).unwrap_or(AIR));
                out.push(Broke { at, block });
                self.notice(at);
            }
        }
        out
    }
}
