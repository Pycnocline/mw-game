//! 充电垫的暂定配方（待平衡、待设计）：空电池加电，变成同级满电池。
//!
//! 分片 `power-energy-storage` 的 `cell_tN_empty` 是空电池，`cell_tN` 是满电池（容量 2000、16000、120000）。
//! 充电垫是普通物品机器，一件空电池耗掉整块电池的电量换成一件满电池，不动物品栈的数据。
//! 一次性电池没有对应的空电池，不能充。等有手持设备要耗电时，再把电量统一成物品电量键。
//! 一档充电垫只充一级电池，三档充电垫充一至三级；耗时按额定功率算，一档约 20 单位/秒、三档约 280 单位/秒。
//! 编号带 `shardm_charge_` 前缀。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 一条暂定配方：工位、电池级别、电量（单位）。
struct Row {
    station: &'static str,
    tier: u8,
    units: u64,
}

const ROWS: &[Row] = &[
    Row {
        station: "charge_pad_t1",
        tier: 1,
        units: 2_000,
    },
    Row {
        station: "charge_pad_t3",
        tier: 1,
        units: 2_000,
    },
    Row {
        station: "charge_pad_t3",
        tier: 2,
        units: 16_000,
    },
    Row {
        station: "charge_pad_t3",
        tier: 3,
        units: 120_000,
    },
];

/// 耗时：电量除以工位每步能量份数，每步 50 毫秒。
fn time_ms(r: &Row) -> Option<u64> {
    let b = station_balance(r.station)?;
    Some(r.units / u64::from(b.power) * super::balance::STEP_MS)
}

/// 充电垫配方。`exists` 判断物品键是否已登记，缺料的配方跳过。
pub fn charge_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter_map(|r| {
            let (empty, full) = (
                format!("cell_t{}_empty", r.tier),
                format!("cell_t{}", r.tier),
            );
            if !exists(&empty) || !exists(&full) {
                return None;
            }
            let b = station_balance(r.station)?;
            let ms = time_ms(r)?;
            Some(json!({
                "id": format!("{PROVISIONAL_PREFIX}charge_{}_{}", r.station, r.tier),
                "station": r.station,
                "output": {"item": full, "count": 1},
                "inputs": [{"item": empty, "count": 1}],
                "time_ms": ms, "energy": energy_for(b, ms)}))
        })
        .collect()
}
