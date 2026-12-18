//! 储能、抽水蓄能与输电运行时命令解析与执行。

use crate::system::{CabinetEntry, GridStoreSystem, LineSpec, StationEntry};
use mw_gridstore::{cable_tier_ok, parallel_capacity, Cabinet, HeadPolicy, Station, CABINETS};

fn next_num<T: std::str::FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

pub(crate) fn exec_cmd(
    sys: &mut GridStoreSystem,
    now_ms: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "电网储能命令须为 UTF-8")?;
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("电网储能命令不能为空")?;
    if !sys.has_active_flow() {
        sys.now_ms = sys.now_ms.max(now_ms);
    }
    match op {
        "cabinet_add" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let tier: u8 = next_num(&mut parts, "tier")?;
            ensure_end(&mut parts)?;
            if sys.cabinets.contains_key(&id) {
                return Err("储能柜编号已存在".into());
            }
            let spec = CABINETS
                .iter()
                .copied()
                .find(|c| c.tier == tier)
                .ok_or("储能柜等级仅支持 1 至 3")?;
            sys.cabinets.insert(
                id,
                CabinetEntry {
                    tier,
                    cabinet: Cabinet::new(spec),
                    charge_units: 0,
                    discharge_units: 0,
                },
            );
            sys.dirty = true;
            Ok(Vec::new())
        }
        "cabinet_mode" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let charge_units: u64 = next_num(&mut parts, "charge_units")?;
            let discharge_units: u64 = next_num(&mut parts, "discharge_units")?;
            ensure_end(&mut parts)?;
            let entry = sys.cabinets.get_mut(&id).ok_or("指定储能柜不存在")?;
            entry.charge_units = charge_units;
            entry.discharge_units = discharge_units;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "pumped_add" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let max_water: u64 = next_num(&mut parts, "max_water")?;
            let head: u32 = next_num(&mut parts, "head")?;
            let policy = match parts.next().ok_or("缺少水头策略")? {
                "recompute" => HeadPolicy::Recompute,
                "bookkeep" => HeadPolicy::BookKeep,
                other => return Err(format!("未知水头策略：{other}")),
            };
            ensure_end(&mut parts)?;
            if max_water == 0 || head == 0 || sys.stations.contains_key(&id) {
                return Err("抽水蓄能电站编号重复或参数无效".into());
            }
            sys.stations.insert(
                id,
                StationEntry {
                    head,
                    broken: false,
                    policy,
                    station: Station::new(max_water, head, policy),
                    pump_supply: 0,
                    turbine_demand: 0,
                },
            );
            sys.dirty = true;
            Ok(Vec::new())
        }
        "pumped_mode" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let pump_supply: u64 = next_num(&mut parts, "pump_supply")?;
            let turbine_demand: u64 = next_num(&mut parts, "turbine_demand")?;
            ensure_end(&mut parts)?;
            let entry = sys.stations.get_mut(&id).ok_or("指定电站不存在")?;
            entry.pump_supply = pump_supply;
            entry.turbine_demand = turbine_demand;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "pumped_head" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let head: u32 = next_num(&mut parts, "head")?;
            ensure_end(&mut parts)?;
            let entry = sys.stations.get_mut(&id).ok_or("指定电站不存在")?;
            entry.head = head;
            entry.station.set_head(head);
            sys.dirty = true;
            Ok(Vec::new())
        }
        "pumped_broken" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let flag: u8 = next_num(&mut parts, "broken")?;
            ensure_end(&mut parts)?;
            if flag > 1 {
                return Err("故障标志仅支持 0 或 1".into());
            }
            let entry = sys.stations.get_mut(&id).ok_or("指定电站不存在")?;
            entry.broken = flag == 1;
            entry.station.set_broken(entry.broken);
            sys.dirty = true;
            Ok(Vec::new())
        }
        "line_add" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let tier: u8 = next_num(&mut parts, "tier")?;
            let count: u8 = next_num(&mut parts, "count")?;
            let segment_tier: u8 = next_num(&mut parts, "segment_tier")?;
            ensure_end(&mut parts)?;
            if sys.lines.contains_key(&id) {
                return Err("输电线路编号已存在".into());
            }
            if !cable_tier_ok(tier, segment_tier) {
                return Err("输电线缆电压等级低于区段等级".into());
            }
            let capacity = parallel_capacity(tier, count).ok_or("输电线缆等级或并联根数无效")?;
            sys.lines.insert(
                id,
                LineSpec {
                    tier,
                    count,
                    segment_tier,
                    capacity,
                },
            );
            sys.dirty = true;
            Ok(capacity.to_le_bytes().to_vec())
        }
        _ => Err(format!("未知电网储能命令：{op}")),
    }
}
