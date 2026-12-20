//! 农田与作物台账的版本化编解码（复用 `mw_crops::Plot` / `Soil` 与 `mw_genome` 编码器）。

use crate::packs::farm_data::{valid_water, Water};
use mw_crops::{Plot, Soil};
use mw_genome::{Dec, Enc};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const SAVE_VERSION: u32 = 1;
// 旧读器读完 v1 的地块列表即返回。新读器还可读取附加的水源采样缓存。
const WATER_V1: u32 = u32::from_le_bytes(*b"MWI1");
const UNSAMPLED: u64 = u64::MAX;
const MAX_PLOTS: usize = 500_000;

/// 单格耕地及其上可选的种植记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlotCell {
    pub soil: Soil,
    pub plot: Option<Plot>,
    /// 半径内各区块最近一次采样的水源数。旧档未采样时，首次加载再重建。
    pub water: Option<Water>,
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
    if cells.values().any(|c| c.water.is_some()) {
        e.u32(WATER_V1);
        for cell in cells.values() {
            e.u64(cell.water.map_or(UNSAMPLED, u64::from_le_bytes));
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
        if out
            .insert(
                pos,
                PlotCell {
                    soil,
                    plot,
                    water: None,
                },
            )
            .is_some()
        {
            return Err("重复的耕地坐标".into());
        }
    }
    if !d.is_empty() {
        if d.u32()? != WATER_V1 {
            return Err("未知的农田灌溉缓存版本".into());
        }
        for (&pos, cell) in &mut out {
            cell.water = match d.u64()? {
                UNSAMPLED => None,
                n if valid_water(pos, n.to_le_bytes()) => Some(n.to_le_bytes()),
                _ => return Err("非法的灌溉计数".into()),
            };
        }
        d.finish()?;
    }
    Ok(out)
}
