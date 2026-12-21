//! Blueprints from JSON, with block names resolved against a registry.

use crate::blueprint::{Blueprint, Cell, PortKind, Slot, Telescope};
use mw_world::{BlockId, BlockRegistry};
use serde::Deserialize;

#[derive(Debug, PartialEq, Eq)]
pub struct BlueprintError(pub String);

impl std::fmt::Display for BlueprintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Deserialize)]
struct CellDef {
    at: [i32; 3],
    /// Block names. For a port also `port`.
    blocks: Vec<String>,
    port: Option<PortKind2>,
    #[serde(default)]
    optional: bool,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum PortKind2 {
    ItemIn,
    ItemOut,
    FluidIn,
    FluidOut,
    Power,
    Supply,
    Exhaust,
}

#[derive(Deserialize)]
struct TelescopeDef {
    step: [i32; 3],
    cells: Vec<CellDef>,
    #[serde(default)]
    tail: Vec<CellDef>,
    min: u32,
    max: u32,
}

#[derive(Deserialize)]
struct BlueprintDef {
    id: String,
    controllers: Vec<String>,
    cells: Vec<CellDef>,
    telescope: Option<TelescopeDef>,
}

/// 蓝图里的方块名换成编号。名字前加 `?` 表示可选：方块表里没有这个方块就跳过（观察窗用它）。方块表里有 `_ready`、`_lit` 发光变体（见 [`mw_world::glow`]）的，
/// 变体排在本名之后一并收下，设备成形与运转时部件换了外观，结构照样成形。
fn blocks(reg: &dyn BlockRegistry, names: &[String]) -> Result<Vec<BlockId>, BlueprintError> {
    let mut out = Vec::new();
    for n in names {
        if let Some(optional) = n.strip_prefix('?') {
            out.extend(reg.lookup(optional));
            continue;
        }
        out.push(
            reg.lookup(n)
                .ok_or_else(|| BlueprintError(format!("unknown block {n}")))?,
        );
        for suffix in [mw_world::glow::READY_SUFFIX, mw_world::glow::LIT_SUFFIX] {
            out.extend(reg.lookup(&format!("{n}{suffix}")));
        }
    }
    Ok(out)
}

fn cell(reg: &dyn BlockRegistry, d: &CellDef) -> Result<Cell, BlueprintError> {
    let allowed = blocks(reg, &d.blocks)?;
    let slot = match d.port {
        None => Slot::Shell {
            allowed,
            optional: d.optional,
        },
        Some(p) => Slot::Port {
            kind: match p {
                PortKind2::ItemIn => PortKind::ItemIn,
                PortKind2::ItemOut => PortKind::ItemOut,
                PortKind2::FluidIn => PortKind::FluidIn,
                PortKind2::FluidOut => PortKind::FluidOut,
                PortKind2::Power => PortKind::Power,
                PortKind2::Supply => PortKind::Supply,
                PortKind2::Exhaust => PortKind::Exhaust,
            },
            allowed,
            optional: d.optional,
        },
    };
    Ok(Cell { at: d.at, slot })
}

fn cells(reg: &dyn BlockRegistry, v: &[CellDef]) -> Result<Vec<Cell>, BlueprintError> {
    v.iter().map(|c| cell(reg, c)).collect()
}

impl Blueprint {
    /// Parse one blueprint. Unknown block names and bad telescope bounds are errors.
    pub fn from_json(text: &str, reg: &dyn BlockRegistry) -> Result<Self, BlueprintError> {
        let d: BlueprintDef =
            serde_json::from_str(text).map_err(|e| BlueprintError(e.to_string()))?;
        let telescope = match &d.telescope {
            None => None,
            Some(t) if t.min > t.max => {
                return Err(BlueprintError(format!("{}: telescope min > max", d.id)))
            }
            Some(t) => Some(Telescope {
                step: t.step,
                cells: cells(reg, &t.cells)?,
                tail: cells(reg, &t.tail)?,
                min: t.min,
                max: t.max,
            }),
        };
        Ok(Blueprint {
            controllers: blocks(reg, &d.controllers)?,
            cells: cells(reg, &d.cells)?,
            id: d.id,
            telescope,
        })
    }
}
