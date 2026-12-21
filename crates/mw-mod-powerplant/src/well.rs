//! 裂变堆芯的堆芯井：5×5 格不是蓝图格，里面放的燃料棒、慢化块、散热片由这里读出来交给设备。
//!
//! 每次结构复检后，对每座裂变堆芯读一遍 25 格的方块；这一批事件里被动过的格子算“重放”，
//! 燃料棒重放就换一根新的，没动过的燃料棒保留寿命（耗尽的也保留，直到玩家拆掉再放）。

use crate::device::Device;
use mw_reactor::fission::Cell;
use mw_structure::power_plants as bp;
use mw_structure::Facing;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World};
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
        world: &World,
        pos: BlockPos,
        facing: Facing,
        changed: &BTreeSet<BlockPos>,
    ) {
        for row in 0..bp::FISSION_ROWS {
            for col in 0..bp::FISSION_ROWS {
                let at = pos.offset(facing.rotate(bp::well_cell(row, col)));
                let cell = world
                    .block(at)
                    .and_then(|b| self.0.get(&b).copied())
                    .unwrap_or(Cell::Empty);
                device.set_cell(
                    (row * bp::FISSION_ROWS + col) as usize,
                    cell,
                    changed.contains(&at),
                );
            }
        }
    }
}
