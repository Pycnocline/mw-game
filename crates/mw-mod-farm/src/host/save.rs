//! 农田域的编码：`farm_plots` 现在只有一个写编码器（v4 = `mw-mod-farm` 状态加水源缓存）。
//! v1 是单机旧版的地块列表，只在读档时一次性导入模块，下次存档即写成 v4。

use super::site::pos_of;
use super::water::{valid_water, Water};
use crate::FarmSystem;
use mw_crops::{Plot, Soil};
use mw_genome::{Dec, Enc};
use mw_runtime::System;
use mw_world::BlockPos;
use std::collections::BTreeMap;

const LEGACY_VERSION: u32 = 1;
const SAVE_VERSION: u32 = 4;
/// 温室模块之前的版本，内层状态按自己的版本号读。
const NO_MODULES_VERSION: u32 = 3;
// 旧读器读完 v1 的地块列表即返回。新读器还可读取附加的水源采样缓存。
const WATER_V1: u32 = u32::from_le_bytes(*b"MWI1");
const UNSAMPLED: u64 = u64::MAX;
const MAX_PLOTS: usize = 500_000;

/// 水源缓存：键是耕地坐标，值是半径内各区块最近一次采样的水源数。
pub type WaterCache = BTreeMap<BlockPos, Water>;

/// 编码成 v4：模块状态加水源缓存。
pub fn encode(farm: &FarmSystem, cache: &WaterCache) -> Vec<u8> {
    let mut e = Enc::default();
    e.u32(SAVE_VERSION).bytes(&farm.save());
    e.u32(cache.len() as u32);
    for (pos, water) in cache {
        e.u32(pos.x as u32).u32(pos.y as u32).u32(pos.z as u32);
        e.u64(u64::from_le_bytes(*water));
    }
    e.finish()
}

/// 读入存档：`fresh` 是尚未装入状态的空系统，v1 经 `adopt` 导入，v4 经模块的恢复入口。
pub fn decode(bytes: &[u8], fresh: &FarmSystem) -> Result<(FarmSystem, WaterCache), String> {
    let mut d = Dec::new(bytes);
    match d.u32()? {
        LEGACY_VERSION => decode_legacy(bytes, fresh),
        v @ (NO_MODULES_VERSION | SAVE_VERSION) => {
            let farm = fresh.restore(v, d.bytes()?)?;
            let mut cache = WaterCache::new();
            for _ in 0..d.u32()? {
                let pos = BlockPos::new(d.u32()? as i32, d.u32()? as i32, d.u32()? as i32);
                let n = d.u64()?;
                if !valid_water(pos, n.to_le_bytes()) {
                    return Err("非法的灌溉计数".into());
                }
                cache.insert(pos, n.to_le_bytes());
            }
            d.finish()?;
            Ok((farm, cache))
        }
        v => Err(format!("不支持的农田存档版本 {v}")),
    }
}

fn decode_legacy(bytes: &[u8], fresh: &FarmSystem) -> Result<(FarmSystem, WaterCache), String> {
    let mut d = Dec::new(bytes);
    d.u32()?;
    let count = d.u32()? as usize;
    if count > MAX_PLOTS {
        return Err(format!("农田数量越界 {count}"));
    }
    let mut cells = Vec::with_capacity(count);
    for _ in 0..count {
        let pos = BlockPos::new(d.u32()? as i32, d.u32()? as i32, d.u32()? as i32);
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

    /// v3 的内层状态就是 v4 去掉末尾两个温室模块字节。
    #[test]
    fn a_save_from_before_greenhouse_modules_still_loads() {
        let fresh = crate::host::empty_farm(&crate::host::SharedSite::new());
        let inner = fresh.save();
        let mut e = Enc::default();
        e.u32(NO_MODULES_VERSION).bytes(&inner[..inner.len() - 2]);
        e.u32(0);
        assert!(decode(&e.finish(), &fresh).is_ok());
    }
}
