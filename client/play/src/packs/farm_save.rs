//! 农田与作物台账的版本化编解码（复用 `mw_crops::Plot` / `Soil` 与 `mw_genome` 编码器）。

use mw_crops::{Plot, Soil};
use mw_genome::{Dec, Enc};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const SAVE_VERSION: u32 = 1;
const MAX_PLOTS: usize = 500_000;

/// 单格耕地及其上可选的种植记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlotCell {
    pub soil: Soil,
    pub plot: Option<Plot>,
}

pub(crate) fn encode_plots(cells: &BTreeMap<BlockPos, PlotCell>) -> Vec<u8> {
    let mut e = Enc::default();
    e.u32(SAVE_VERSION).u32(cells.len() as u32);
    for (pos, cell) in cells {
        e.u32(pos.x as u32).u32(pos.y as u32).u32(pos.z as u32);
        cell.soil.encode(&mut e);
        match &cell.plot {
            Some(plot) => {
                e.u8(1);
                plot.encode(&mut e);
            }
            None => {
                e.u8(0);
            }
        }
    }
    e.finish()
}

pub(crate) fn decode_plots(bytes: &[u8]) -> Result<BTreeMap<BlockPos, PlotCell>, String> {
    let mut d = Dec::new(bytes);
    let version = d.u32()?;
    if version != SAVE_VERSION {
        return Err(format!("不支持的农田存档版本 {version}"));
    }
    let count = d.u32()? as usize;
    if count > MAX_PLOTS {
        return Err(format!("农田数量越界 {count}"));
    }
    let mut out = BTreeMap::new();
    for _ in 0..count {
        let pos = BlockPos::new(d.u32()? as i32, d.u32()? as i32, d.u32()? as i32);
        let soil = Soil::decode(&mut d)?;
        let plot = match d.u8()? {
            0 => None,
            1 => Some(Plot::decode(&mut d)?),
            v => return Err(format!("非法作物存在标志 {v}")),
        };
        out.insert(pos, PlotCell { soil, plot });
    }
    Ok(out)
}
