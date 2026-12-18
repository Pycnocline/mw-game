//! 储能、抽水蓄能与输电系统二进制存档编码与解码。

use crate::system::{CabinetEntry, GridStoreSystem, LineSpec, StationEntry};
use mw_gridstore::{
    cable_tier_ok, parallel_capacity, Cabinet, HeadPolicy, Meter, Station, CABINETS,
};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

pub(crate) fn save_state(sys: &GridStoreSystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(sys.now_ms)
        .u64(sys.total_charged_mu)
        .u64(sys.total_discharged_mu)
        .u32(u32::from(sys.dirty))
        .bytes(&sys.meter.encode());

    w.u32(sys.cabinets.len() as u32);
    for (&id, e) in &sys.cabinets {
        w.u32(id)
            .u32(u32::from(e.tier))
            .bytes(&e.cabinet.encode())
            .u64(e.charge_units)
            .u64(e.discharge_units);
    }

    w.u32(sys.stations.len() as u32);
    for (&id, e) in &sys.stations {
        let pol = match e.policy {
            HeadPolicy::Recompute => 0u32,
            HeadPolicy::BookKeep => 1u32,
        };
        w.u32(id)
            .u32(e.head)
            .u32(u32::from(e.broken))
            .u32(pol)
            .bytes(&e.station.encode())
            .u64(e.pump_supply)
            .u64(e.turbine_demand);
    }

    w.u32(sys.lines.len() as u32);
    for (&id, l) in &sys.lines {
        w.u32(id)
            .u32(u32::from(l.tier))
            .u32(u32::from(l.count))
            .u32(u32::from(l.segment_tier));
    }
    w.finish()
}

pub(crate) fn restore_state(
    expected_version: u32,
    version: u32,
    bytes: &[u8],
) -> Result<GridStoreSystem, String> {
    if version != expected_version {
        return Err(format!("不支持的电网储能系统版本 {version}"));
    }
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let total_charged_mu = r.u64()?;
    let total_discharged_mu = r.u64()?;
    let dirty_flag = r.u32()?;
    if dirty_flag > 1 {
        return Err("电网储能存档脏标记非法".into());
    }
    let meter = Meter::decode(r.bytes()?).map_err(|e| format!("仪表状态解码失败：{e:?}"))?;

    let c_len = r.u32()? as usize;
    let mut cabinets = BTreeMap::new();
    for _ in 0..c_len {
        let id = r.u32()?;
        let tier = u8::try_from(r.u32()?).map_err(|_| "储能柜等级溢出")?;
        if !CABINETS.iter().any(|c| c.tier == tier) {
            return Err(format!("储能柜存档等级非法：{tier}"));
        }
        let cabinet =
            Cabinet::decode(r.bytes()?).map_err(|e| format!("储能柜状态解码失败：{e:?}"))?;
        let charge_units = r.u64()?;
        let discharge_units = r.u64()?;
        cabinets.insert(
            id,
            CabinetEntry {
                tier,
                cabinet,
                charge_units,
                discharge_units,
            },
        );
    }

    let s_len = r.u32()? as usize;
    let mut stations = BTreeMap::new();
    for _ in 0..s_len {
        let id = r.u32()?;
        let head = r.u32()?;
        let broken_flag = r.u32()?;
        if broken_flag > 1 {
            return Err("电站故障标志非法".into());
        }
        let policy = match r.u32()? {
            0 => HeadPolicy::Recompute,
            1 => HeadPolicy::BookKeep,
            _ => return Err("电站水头策略编号非法".into()),
        };
        let station =
            Station::decode(r.bytes()?).map_err(|e| format!("电站状态解码失败：{e:?}"))?;
        let pump_supply = r.u64()?;
        let turbine_demand = r.u64()?;
        stations.insert(
            id,
            StationEntry {
                head,
                broken: broken_flag == 1,
                policy,
                station,
                pump_supply,
                turbine_demand,
            },
        );
    }

    let l_len = r.u32()? as usize;
    let mut lines = BTreeMap::new();
    for _ in 0..l_len {
        let id = r.u32()?;
        let tier = u8::try_from(r.u32()?).map_err(|_| "线缆等级溢出")?;
        let count = u8::try_from(r.u32()?).map_err(|_| "线缆根数溢出")?;
        let segment_tier = u8::try_from(r.u32()?).map_err(|_| "区段等级溢出")?;
        if !cable_tier_ok(tier, segment_tier) {
            return Err("输电线路存档等级非法".into());
        }
        let capacity = parallel_capacity(tier, count).ok_or("输电线路存档规格非法")?;
        lines.insert(
            id,
            LineSpec {
                tier,
                count,
                segment_tier,
                capacity,
            },
        );
    }
    if !r.is_empty() {
        return Err("电网储能存档存在多余字节".into());
    }

    Ok(GridStoreSystem {
        now_ms,
        total_charged_mu,
        total_discharged_mu,
        dirty: dirty_flag == 1,
        cabinets,
        stations,
        lines,
        meter,
    })
}
