//! 单机与服务端共用的落地规则：方块表怎样换算成阻力，一步炸完要清掉哪些格、留下什么。

use crate::cell::classify;
use crate::{Blown, Cell, CellKind, Pos, Spoils};
use mw_runtime::coord;
use mw_world::{BlockId, BlockRegistry};

/// 一张方块表的爆炸规则，按方块编号查。
#[derive(Clone, Debug, Default)]
pub struct Rules {
    cells: Vec<Cell>,
    /// 门的另一半在上面（1）还是下面（-1），不是门为 0。
    half: Vec<i8>,
}

impl Rules {
    /// `stateless(名称)` 说明哪些方块是地形或基础建材：它们没有自己的状态，炸掉不丢东西。
    /// 其余方块只有认得出的建材才炸得坏，能右键使用的一律当设备，门除外。
    pub fn new(reg: &dyn BlockRegistry, stateless: impl Fn(&str) -> bool) -> Self {
        let mut out = Self::default();
        for i in 0..reg.len() as u32 {
            let Some(def) = reg.def(BlockId(i)) else {
                out.cells.push(Cell::HARD);
                out.half.push(0);
                continue;
            };
            let half = match &def.name {
                n if n.contains("_door_lower_") => 1,
                n if n.contains("_door_upper_") => -1,
                _ => 0,
            };
            let known = stateless(&def.name) || crate::is_plain_building(&def.name);
            out.cells
                .push(classify(def, !known || (def.usable && half == 0)));
            out.half.push(half);
        }
        out
    }

    /// 已建好的方块数；与方块表长度不符说明还没建或该重建。
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// 还没有建。
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// 某个方块的阻力与去向，表外的编号炸不坏。
    pub fn cell(&self, block: BlockId) -> Cell {
        self.cells
            .get(block.0 as usize)
            .copied()
            .unwrap_or(Cell::HARD)
    }

    /// 一步爆炸落到世界：返回要清成空气的格子（无重复）和炸出来的掉落。
    ///
    /// 波走过之后格子可能已换成别的方块，所以按 `block` 给出的当下内容再核对一遍，
    /// 只清此刻仍炸得坏的。门炸掉一半，另一半一起没，整扇只算一份掉落。
    pub fn wreck(
        &self,
        blown: &Blown,
        block: impl Fn(Pos) -> Option<BlockId>,
        loot: impl Fn(BlockId) -> Option<u32>,
    ) -> (Vec<Pos>, Spoils) {
        let (mut air, mut spoils) = (Vec::new(), Spoils::default());
        let still = |p: Pos, want| block(p).filter(|&b| self.cell(b).kind == want);
        for &p in &blown.fired {
            if still(p, CellKind::Charge).is_some() {
                air.push(p);
            }
        }
        for &p in &blown.broken {
            let Some(id) = still(p, CellKind::Breakable) else {
                continue;
            };
            let half = self.half[id.0 as usize];
            if half != 0 {
                let other = [p[0], p[1] + coord(i32::from(half)), p[2]];
                // 另一半所在的区块没加载：整扇留着，不留半扇门。
                let Some(pair) = block(other) else {
                    continue;
                };
                if self.half.get(pair.0 as usize) == Some(&-half) {
                    air.push(other);
                }
            }
            air.push(p);
            if half >= 0 {
                if let Some(item) = loot(id) {
                    spoils.add(p, item);
                }
            }
        }
        air.sort_unstable();
        air.dedup();
        (air, spoils)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, Registry, AIR};
    use std::collections::BTreeMap;

    #[test]
    fn half_a_door_takes_the_other_half_along_and_changed_cells_stay() {
        let mut reg = Registry::new();
        let mut add = |name: &str, usable| {
            let mut def = BlockDef::solid(name, 1);
            def.usable = usable;
            reg.register(def).unwrap()
        };
        let lower = add("base:wooden_door_lower_open", true);
        let upper = add("base:wooden_door_upper_open", true);
        let chest = add("base:chest", true);
        let gear = add("base:gearbox", false);
        let rules = Rules::new(&reg, |name| name != "base:gearbox");
        assert_eq!(rules.cell(chest), Cell::HARD);
        assert_eq!(rules.cell(gear), Cell::HARD);
        assert_eq!(rules.cell(lower).kind, CellKind::Breakable);
        let world: BTreeMap<Pos, BlockId> = [
            ([0, 0, 0], lower),
            ([0, 1, 0], upper),
            ([5, 0, 0], chest),
            ([6, 0, 0], AIR),
            ([7, 15, 0], lower),
        ]
        .into();
        let blown = Blown {
            fired: vec![],
            broken: vec![[0, 1, 0], [5, 0, 0], [6, 0, 0], [7, 15, 0], [9, 9, 9]],
            armed: vec![],
        };
        let (air, spoils) = rules.wreck(&blown, |p| world.get(&p).copied(), |b| Some(b.0));
        assert_eq!(air, [[0, 0, 0], [0, 1, 0]]);
        assert!(spoils.piles(|_| 64).is_empty(), "上半扇不另给掉落");
    }
}
