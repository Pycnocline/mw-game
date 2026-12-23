//! 农田域的编码：`farm_plots` 现在只有一个写编码器（v5 = `mw-mod-farm` 状态加水源缓存）。
//! v1 是单机旧版的地块列表，只在读档时一次性导入模块，下次存档即写成 v5。
//! 末尾可选尾段向后兼容 `MWS1`（旧版树苗）、`MWS2`（多阶段树苗）与 `MWP1`（自然植物）。

use super::sapling::{SaplingState, Saplings, SAPLING_STAGES};
use super::site::pos_of;
use super::water::{valid_water, Water};
use super::wild_plant::{WildPlantKind, WildPlantState, WildPlants};
use crate::coords;
use crate::FarmSystem;
use mw_crops::plant::PlantBlock;
use mw_crops::{Plot, Soil};
use mw_genome::{Dec, Enc};
use mw_runtime::System;
use mw_world::BlockPos;
use std::collections::BTreeMap;

const LEGACY_VERSION: u32 = 1;
const SAVE_VERSION: u32 = 5;
/// 温室模块之前的版本，内层状态按自己的版本号读。
const NO_MODULES_VERSION: u32 = 3;
// 旧读器读完 v1 的地块列表即返回。新读器还可读取附加的水源采样缓存。
const WATER_V1: u32 = u32::from_le_bytes(*b"MWI1");
// v4 起末尾可选的旧版树苗段。
const SAPLINGS_V1: u32 = u32::from_le_bytes(*b"MWS1");
// 新版多阶段树苗段。
const SAPLINGS_V2: u32 = u32::from_le_bytes(*b"MWS2");
// 自然植物（仙人掌、藤蔓、芦苇）段。
const WILD_V1: u32 = u32::from_le_bytes(*b"MWP1");
const UNSAMPLED: u64 = u64::MAX;

/// 水源缓存：键是耕地坐标，值是半径内各区块最近一次采样的水源数。
pub type WaterCache = BTreeMap<BlockPos, Water>;

fn encode_block(block: Option<PlantBlock>) -> u8 {
    match block {
        None => 0,
        Some(PlantBlock::Dark) => 1,
        Some(PlantBlock::Space) => 2,
        Some(PlantBlock::Dry) => 3,
        Some(PlantBlock::Soil) => 4,
    }
}

fn decode_block(code: u8) -> Result<Option<PlantBlock>, String> {
    match code {
        0 => Ok(None),
        1 => Ok(Some(PlantBlock::Dark)),
        2 => Ok(Some(PlantBlock::Space)),
        3 => Ok(Some(PlantBlock::Dry)),
        4 => Ok(Some(PlantBlock::Soil)),
        v => Err(format!("非法的植物受阻原因编码 {v}")),
    }
}

fn write_pos(e: &mut Enc, pos: BlockPos) {
    for v in [pos.x, pos.y, pos.z] {
        coords::put(e, v);
    }
}

fn read_pos(d: &mut Dec<'_>) -> Result<BlockPos, String> {
    Ok(BlockPos::new(
        coords::take(d)?,
        coords::take(d)?,
        coords::take(d)?,
    ))
}

/// 编码成 v5：模块状态、水源缓存以及可选的树苗（`MWS2`）与自然植物（`MWP1`）尾段。
pub fn encode(
    farm: &FarmSystem,
    cache: &WaterCache,
    saplings: &Saplings,
    wild_plants: &WildPlants,
) -> Vec<u8> {
    let mut e = Enc::default();
    e.u32(SAVE_VERSION).bytes(&farm.save());
    e.u32(cache.len() as u32);
    for (pos, water) in cache {
        write_pos(&mut e, *pos);
        e.u64(u64::from_le_bytes(*water));
    }
    if !saplings.0.is_empty() {
        e.u32(SAPLINGS_V2).u32(saplings.0.len() as u32);
        for (pos, state) in &saplings.0 {
            write_pos(&mut e, *pos);
            e.u64(state.planted_ms)
                .u8(state.stage)
                .u64(state.due_ms)
                .u8(encode_block(state.blocked));
        }
    }
    if !wild_plants.0.is_empty() {
        e.u32(WILD_V1).u32(wild_plants.0.len() as u32);
        for (pos, state) in &wild_plants.0 {
            write_pos(&mut e, *pos);
            e.u8(state.kind.code())
                .u64(state.planted_ms)
                .u8(state.max_height)
                .u64(state.due_ms)
                .u8(encode_block(state.blocked));
        }
    }
    e.finish()
}

/// 读入存档：`fresh` 是尚未装入状态的空系统，v1 经 `adopt` 导入，其余经模块的恢复入口。
pub fn decode(
    bytes: &[u8],
    fresh: &FarmSystem,
) -> Result<(FarmSystem, WaterCache, Saplings, WildPlants), String> {
    let mut d = Dec::new(bytes);
    match d.u32()? {
        LEGACY_VERSION => decode_legacy(bytes, fresh)
            .map(|(f, c)| (f, c, Saplings::default(), WildPlants::default())),
        v @ NO_MODULES_VERSION..=SAVE_VERSION => {
            let farm = fresh.restore(v, d.bytes()?)?;
            let mut cache = WaterCache::new();
            for _ in 0..d.u32()? {
                let pos = read_pos(&mut d)?;
                let n = d.u64()?;
                if !valid_water(pos, n.to_le_bytes()) {
                    return Err("非法的灌溉计数".into());
                }
                cache.insert(pos, n.to_le_bytes());
            }
            let (saplings, wild) = decode_tails(&mut d)?;
            d.finish()?;
            Ok((farm, cache, saplings, wild))
        }
        v => Err(format!("不支持的农田存档版本 {v}")),
    }
}

fn decode_tails(d: &mut Dec<'_>) -> Result<(Saplings, WildPlants), String> {
    let mut saplings = Saplings::default();
    let mut wild = WildPlants::default();
    while !d.is_empty() {
        match d.u32()? {
            SAPLINGS_V1 => {
                for _ in 0..d.u32()? {
                    let pos = read_pos(d)?;
                    let due_ms = d.u64()?;
                    saplings.0.insert(
                        pos,
                        SaplingState {
                            planted_ms: 0,
                            stage: SAPLING_STAGES - 1,
                            due_ms,
                            blocked: None,
                        },
                    );
                }
            }
            SAPLINGS_V2 => {
                for _ in 0..d.u32()? {
                    let pos = read_pos(d)?;
                    let planted_ms = d.u64()?;
                    let stage = d.u8()?;
                    let due_ms = d.u64()?;
                    let blocked = decode_block(d.u8()?)?;
                    saplings.0.insert(
                        pos,
                        SaplingState {
                            planted_ms,
                            stage: stage.min(SAPLING_STAGES - 1),
                            due_ms,
                            blocked,
                        },
                    );
                }
            }
            WILD_V1 => {
                for _ in 0..d.u32()? {
                    let pos = read_pos(d)?;
                    let kind = WildPlantKind::from_code(d.u8()?)
                        .ok_or_else(|| "未知的自然植物类型".to_owned())?;
                    let planted_ms = d.u64()?;
                    let max_height = d.u8()?;
                    let due_ms = d.u64()?;
                    let blocked = decode_block(d.u8()?)?;
                    wild.0.insert(
                        pos,
                        WildPlantState {
                            kind,
                            planted_ms,
                            max_height,
                            due_ms,
                            blocked,
                        },
                    );
                }
            }
            _ => return Err("未知的农田存档尾段".into()),
        }
    }
    Ok((saplings, wild))
}

fn decode_legacy(bytes: &[u8], fresh: &FarmSystem) -> Result<(FarmSystem, WaterCache), String> {
    let mut d = Dec::new(bytes);
    d.u32()?;
    let count = d.u32()? as usize;
    // 条数不设上限，预分配按剩余数据夹紧，损坏的条数读到末尾即报错。
    let mut cells = Vec::with_capacity(count.min(bytes.len() / 12));
    for _ in 0..count {
        let pos = read_pos(&mut d)?;
        let soil = Soil::decode(&mut d)?;
        let plot = match d.u8()? {
            0 => None,
            1 => Some(Plot::decode(&mut d)?),
            v => return Err(format!("非法作物存在标志 {v}")),
        };
        cells.push((pos, soil, plot));
    }
    let mut cache = WaterCache::new();
    if !d.is_empty() {
        if d.u32()? != WATER_V1 {
            return Err("未知的农田灌溉缓存版本".into());
        }
        for &(pos, _, _) in &cells {
            match d.u64()? {
                UNSAMPLED => {}
                n if valid_water(pos, n.to_le_bytes()) => {
                    cache.insert(pos, n.to_le_bytes());
                }
                _ => return Err("非法的灌溉计数".into()),
            }
        }
        d.finish()?;
    }
    let mut farm = fresh.clone();
    for (pos, soil, plot) in cells {
        let at = pos_of(pos);
        match plot {
            Some(plot) => farm.adopt(at, plot, soil),
            None => farm.adopt_tilled(at, soil),
        }
        .map_err(|_| "重复的耕地坐标".to_string())?;
    }
    Ok((farm, cache))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v3 的内层状态就是现在的去掉末尾：两个温室模块字节和四个字节的温水。
    #[test]
    fn a_save_from_before_greenhouse_modules_still_loads() {
        let fresh = crate::host::empty_farm(&crate::host::SharedSite::new());
        let inner = fresh.save();
        let mut e = Enc::default();
        e.u32(NO_MODULES_VERSION).bytes(&inner[..inner.len() - 6]);
        e.u32(0);
        assert!(decode(&e.finish(), &fresh).is_ok());
    }
}
