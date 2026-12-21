//! 方块名到结构部件的对照：储能单元、外壳和能量口。

use mw_structure::array_blueprint::{
    energy_port_names, ARRAY_CELLS, ARRAY_CONTROLLER, ARRAY_SHELLS,
};
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

/// 一种结构部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 储能单元，序号对应 `mw_gridstore::UNITS`。
    Cell(usize),
    /// 外壳，带档位。
    Shell(u8),
    /// 能量口，带档位与宽度。
    Port {
        /// 能级。
        tier: u8,
        /// 宽度，1、2 或 4。
        width: u8,
    },
}

/// 方块表里认得的控制器和部件。
pub struct Parts {
    /// 控制器方块。
    pub controller: Option<BlockId>,
    by_block: BTreeMap<BlockId, Part>,
}

fn tier_of(name: &str) -> Option<u8> {
    name.rsplit("_t").next()?.split('_').next()?.parse().ok()
}

impl Parts {
    /// 按方块名解析；缺的方块当作没有。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        let mut by_block = BTreeMap::new();
        for (i, name) in ARRAY_CELLS.iter().enumerate() {
            if let Some(id) = blocks.lookup(name) {
                by_block.insert(id, Part::Cell(i));
            }
        }
        for name in ARRAY_SHELLS {
            if let (Some(id), Some(tier)) = (blocks.lookup(name), tier_of(name)) {
                by_block.insert(id, Part::Shell(tier));
            }
        }
        for name in energy_port_names() {
            let width = name.rsplit("_w").next().and_then(|w| w.parse().ok());
            if let (Some(id), Some(tier), Some(width)) =
                (blocks.lookup(&name), tier_of(&name), width)
            {
                by_block.insert(id, Part::Port { tier, width });
            }
        }
        Self {
            controller: blocks.lookup(ARRAY_CONTROLLER),
            by_block,
        }
    }

    /// 方块对应的部件。
    pub fn part(&self, block: BlockId) -> Option<Part> {
        self.by_block.get(&block).copied()
    }
}
