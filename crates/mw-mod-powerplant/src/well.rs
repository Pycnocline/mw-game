//! 裂变堆芯的堆芯井：5×5 格不是蓝图格，里面放的燃料棒、慢化块、散热片由这里读出来交给设备。
//!
//! 每次结构复检后，对每座裂变堆芯读一遍 25 格的方块；这一批事件里被动过的格子算“重放”，
//! 燃料棒重放就换一根新的，没动过的燃料棒保留寿命（耗尽的也保留，直到玩家拆掉再放）。

use crate::device::Device;
use mw_reactor::fission::Cell;
use mw_structure::power_plants as bp;
use mw_structure::Facing;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};

/// 堆芯井里认得的方块。
#[derive(Clone, Default)]
pub(crate) struct Well(BTreeMap<BlockId, Cell>);

impl Well {
    /// 按当前世界的登记表解析。
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        let mut map = BTreeMap::new();
        for (name, cell) in [
            (bp::FISSION_ROD_BLOCK, Cell::Rod),
            (bp::MODERATOR_BLOCK, Cell::Moderator),
            (bp::SINK_BLOCK, Cell::Sink),
            (bp::PLATING_BLOCK, Cell::Plating),
            (bp::COOLANT_CELL_BLOCK, Cell::Coolant),
        ] {
            if let Some(id) = blocks.lookup(name) {
                map.insert(id, cell);
            }
        }
        Self(map)
    }

    /// 把 `pos` 处控制器的堆芯井现状交给设备。`changed` 是这一批事件里被动过的位置。
    pub(crate) fn sync(
        &self,
        device: &mut dyn Device,
        world: &dyn BlockAccess,
        pos: BlockPos,
        facing: Facing,
        changed: &BTreeSet<BlockPos>,
    ) {
        for row in 0..bp::FISSION_ROWS {
            for col in 0..bp::FISSION_ROWS {
                let at = pos.offset(facing.rotate(bp::well_cell(row, col)));
                // 没载入的格子保持设备里原来的样子，区块回来再读。
                let Some(block) = world.block(at) else {
                    continue;
                };
                let cell = self.0.get(&block).copied().unwrap_or(Cell::Empty);
                device.set_cell(
                    (row * bp::FISSION_ROWS + col) as usize,
                    cell,
                    changed.contains(&at),
                );
            }
        }
    }
}

/// 聚变环的约束磁体格：位置由蓝图给定，这里读出方块名交给设备核对级别。
#[derive(Clone, Default)]
pub(crate) struct Magnets(BTreeMap<BlockId, String>);

impl Magnets {
    /// 按当前世界的登记表解析。
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self(
            bp::fusion_magnet_blocks()
                .into_iter()
                .filter_map(|n| Some((blocks.lookup(&n)?, n)))
                .collect(),
        )
    }

    /// 把 `pos` 处控制器四个磁体格现有的磁体交给设备。
    pub(crate) fn sync(
        &self,
        device: &mut dyn Device,
        world: &dyn BlockAccess,
        pos: BlockPos,
        facing: Facing,
    ) {
        let found: Vec<&str> = bp::FUSION_MAGNET_CELLS
            .iter()
            .filter_map(|&d| world.block(pos.offset(facing.rotate(d))))
            .filter_map(|b| self.0.get(&b).map(String::as_str))
            .collect();
        device.set_magnets(&found);
    }
}
