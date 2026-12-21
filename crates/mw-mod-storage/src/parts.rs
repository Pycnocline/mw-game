//! 方块名到结构部件的对照：储能单元、外壳和能量口。

use mw_gridstore::power_energy_storage_later::CellKind;
use mw_gridstore::UNITS;
use mw_structure::array_blueprint::{
    energy_port_names, ARRAY_CELLS, ARRAY_CONTROLLER, ARRAY_SHELLS,
};
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

/// 一种结构部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 储能单元：最低外壳档、容量（单位）、自放电（单位/秒）。
    Cell {
        /// 最低外壳档。
        min_shell: u8,
        /// 容量，单位。
        capacity_units: u64,
        /// 自放电，单位每秒。
        leak: u64,
    },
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

/// 单元方块对应的规则：前三种取自 `mw_gridstore::UNITS`，后三种取自后期储能规则。
fn cell_part(name: &str) -> Option<Part> {
    let bare = name.strip_prefix("base:").unwrap_or(name);
    if let Some(u) = UNITS.iter().find(|u| u.id == bare) {
        return Some(Part::Cell {
            min_shell: u.min_shell,
            capacity_units: u.capacity_units,
            leak: u.leak,
        });
    }
    let kind = CellKind::from_id(name)?;
    Some(Part::Cell {
        min_shell: kind.min_shell(),
        capacity_units: kind.capacity_units(),
        leak: kind.leak_units_per_s(),
    })
}

fn tier_of(name: &str) -> Option<u8> {
    name.rsplit("_t").next()?.split('_').next()?.parse().ok()
}

impl Parts {
    /// 按方块名解析；缺的方块当作没有。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        let mut by_block = BTreeMap::new();
        for name in ARRAY_CELLS {
            if let (Some(id), Some(cell)) = (blocks.lookup(name), cell_part(name)) {
                by_block.insert(id, cell);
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
