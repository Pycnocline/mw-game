//! 冲击波眼里的格子：阻力多大、会不会被炸掉、是不是炸药。

use crate::{Pos, CHARGE_BLOCK, CHARGE_LIT_BLOCK};
use mw_world::block::UNBREAKABLE;
use mw_world::{BlockDef, ToolKind, CHUNK_VOLUME};

/// 一格的去向。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum CellKind {
    /// 波能穿过，格子保持原样：空气和流体。
    #[default]
    Open = 0,
    /// 波到了就炸掉。
    Breakable = 1,
    /// 炸药：波到了就点着。
    Charge = 2,
    /// 完全挡住波，炸不坏：机器、容器、管线和不可破坏的方块。
    Hard = 3,
}

/// 一格的阻力与去向。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    /// 正面穿过这一格扣掉的强度，斜着穿过按距离多扣。
    pub resist: u8,
    /// 波到了以后怎样。
    pub kind: CellKind,
}

impl Cell {
    /// 空气。
    pub const AIR: Self = Self::new(8, CellKind::Open);
    /// 炸药本身几乎不挡波。
    pub const CHARGE: Self = Self::new(8, CellKind::Charge);
    /// 炸不坏的方块。
    pub const HARD: Self = Self::new(0, CellKind::Hard);

    /// 指定阻力与去向。
    pub const fn new(resist: u8, kind: CellKind) -> Self {
        Self { resist, kind }
    }
}

/// 一个区块的全部格子，按区块内线性下标排列。
pub type ChunkCells = [Cell; CHUNK_VOLUME];

/// 冲击波读到的世界，由宿主实现。
pub trait BlastRead {
    /// 某一格；区块未加载返回 `None`。
    fn cell(&self, pos: Pos) -> Option<Cell>;
    /// 把整个区块写进 `out`；区块未加载返回 `false`，波到此为止。
    fn chunk(&self, chunk: Pos, out: &mut ChunkCells) -> bool;
}

/// 按方块属性判断。`device` 表示这种方块带有自己的状态（机器、容器、管线），
/// 炸掉会丢东西，因此一律挡住。
pub fn classify(def: &BlockDef, device: bool) -> Cell {
    if def.name == CHARGE_BLOCK || def.name == CHARGE_LIT_BLOCK {
        return Cell::CHARGE;
    }
    if def.fluid.is_some() || def.liquid {
        // 水把波闷住，自己不会被炸没。
        return Cell::new(32, CellKind::Open);
    }
    if !def.visible && !def.solid {
        return Cell::AIR;
    }
    if device || def.break_ms == UNBREAKABLE {
        return Cell::HARD;
    }
    let resist = match def.harvest {
        // 要镐才能挖的是岩石和金属，等级越高越硬。
        Some(h) if h.kind == ToolKind::Pickaxe => 18 + 4 * h.min_tier.min(12),
        _ if !def.solid || !def.opaque => 9,
        _ => 14,
    };
    Cell::new(resist, CellKind::Breakable)
}

/// 工厂与装饰内容里只作建材的方块：没有自己的状态，炸掉不丢东西。
/// 宿主对地形和基础建材之外的方块用它区分建材与设备，认不出的一律当设备。
pub fn is_plain_building(name: &str) -> bool {
    let short = name.strip_prefix("base:").unwrap_or(name);
    // 陈列柜和罐子虽叫装饰，里面能放东西。
    let holds = ["case", "tank", "conduit"];
    ["deco_", "dye_"].iter().any(|p| short.starts_with(p))
        && short != "dye_vat"
        && !holds.iter().any(|w| short.contains(w))
        || ["brick", "concrete", "ceramic_tile"].contains(&short)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::HarvestReq;

    #[test]
    fn rock_is_tougher_than_soil_and_devices_never_break() {
        let soil = BlockDef::solid("base:dirt", 0);
        let mut rock = BlockDef::solid("base:stone", 0);
        rock.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        assert!(classify(&rock, false).resist > classify(&soil, false).resist);
        assert_eq!(classify(&soil, false).kind, CellKind::Breakable);
        assert_eq!(classify(&soil, true), Cell::HARD);
        let mut bedrock = soil;
        bedrock.break_ms = UNBREAKABLE;
        assert_eq!(classify(&bedrock, false), Cell::HARD);
        let charge = BlockDef::solid(CHARGE_BLOCK, 0);
        assert_eq!(classify(&charge, true), Cell::CHARGE);
    }

    #[test]
    fn only_stateless_materials_count_as_building() {
        for name in ["base:deco_wall", "base:dye_red", "base:brick"] {
            assert!(is_plain_building(name), "{name}");
        }
        for name in [
            "base:deco_medal_case",
            "base:dye_vat",
            "base:brick_kiln",
            "base:tank",
        ] {
            assert!(!is_plain_building(name), "{name}");
        }
    }
}
