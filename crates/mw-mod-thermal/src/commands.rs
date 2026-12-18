//! 热能与可再生发电运行时命令解析与执行。

use crate::system::{BoilerUnit, RenewableUnit, ThermalSystem, TurbineUnit};
use mw_thermal::{
    brick_boiler, heat_of, Boiler, Rotor, Turbine, TurbineLimit, ROTORS, SMALL_BOILER,
};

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

fn find_rotor(id: &str) -> Result<Rotor, String> {
    ROTORS
        .iter()
        .copied()
        .find(|r| r.id == id)
        .ok_or_else(|| format!("未知汽轮机转子：{id}"))
}

pub(crate) fn exec_cmd(
    sys: &mut ThermalSystem,
    _now_ms: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "热能命令须为 UTF-8")?;
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("热能命令不能为空")?;

    match op {
        "boiler_add" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let boxes: u32 = next_num(&mut parts, "boxes")?;
            let steam_cap_ml: u64 = next_num(&mut parts, "steam_cap_ml")?;
            let water_ml_s: u64 = next_num(&mut parts, "water_ml_s")?;
            let steam_wanted_ml_s: u64 = next_num(&mut parts, "steam_wanted_ml_s")?;
            ensure_end(&mut parts)?;
            if !(1..=9).contains(&boxes) || steam_cap_ml == 0 || sys.boilers.contains_key(&id) {
                return Err("锅炉编号重复或参数超出有效范围".into());
            }
            let spec = if boxes == 1 {
                SMALL_BOILER
            } else {
                brick_boiler(boxes)
            };
            sys.boilers.insert(
                id,
                BoilerUnit {
                    boxes,
                    boiler: Boiler::new(spec),
                    steam_cap_ml,
                    steam_ml: 0,
                    water_ml_s,
                    steam_wanted_ml_s,
                    fuel_mheat: 0,
                },
            );
            sys.dirty = true;
            Ok(Vec::new())
        }
        "fuel_add" => {
            let boiler_id: u32 = next_num(&mut parts, "boiler_id")?;
            let fuel_id = parts.next().ok_or("缺少燃料名称")?;
            let count: u64 = next_num(&mut parts, "count")?;
            ensure_end(&mut parts)?;
            if count == 0 {
                return Err("燃料数量必须大于 0".into());
            }
            let fuel = heat_of(fuel_id).ok_or_else(|| format!("未知燃料名称：{fuel_id}"))?;
            let add_mheat = fuel
                .heat
                .checked_mul(1000)
                .and_then(|v| v.checked_mul(count))
                .ok_or("燃料热值合计溢出")?;
            let unit = sys.boilers.get_mut(&boiler_id).ok_or("指定锅炉不存在")?;
            unit.fuel_mheat = unit
                .fuel_mheat
                .checked_add(add_mheat)
                .ok_or("燃料总量越界")?;
            sys.dirty = true;
            Ok(unit.fuel_mheat.to_le_bytes().to_vec())
        }
        "turbine_add" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let rotor_name = parts.next().ok_or("缺少转子名称")?;
            let boiler_arg = parts.next().ok_or("缺少关联锅炉编号")?;
            let valve_ml_s: u64 = next_num(&mut parts, "valve_ml_s")?;
            let load_units_s: u64 = next_num(&mut parts, "load_units_s")?;
            let port_cap: u64 = next_num(&mut parts, "port_cap")?;
            ensure_end(&mut parts)?;
            let rotor = find_rotor(rotor_name)?;
            let boiler_id = if boiler_arg == "none" {
                None
            } else {
                let bid: u32 = boiler_arg.parse().map_err(|_| "关联锅炉编号非法")?;
                if !sys.boilers.contains_key(&bid) {
                    return Err("关联锅炉不存在".into());
                }
                Some(bid)
            };
            if sys.turbines.contains_key(&id) {
                return Err("汽轮机编号已存在".into());
            }
            sys.turbines.insert(
                id,
                TurbineUnit {
                    turbine: Turbine::new(rotor),
                    boiler_id,
                    steam_tank_ml: 0,
                    valve_ml_s,
                    load_units_s,
                    port_cap,
                    last_limit: TurbineLimit::None,
                },
            );
            sys.dirty = true;
            Ok(Vec::new())
        }
        "rotor_swap" => {
            let turbine_id: u32 = next_num(&mut parts, "turbine_id")?;
            let rotor_name = parts.next().ok_or("缺少转子名称")?;
            ensure_end(&mut parts)?;
            let rotor = find_rotor(rotor_name)?;
            let unit = sys
                .turbines
                .get_mut(&turbine_id)
                .ok_or("指定汽轮机不存在")?;
            unit.turbine.swap_rotor(rotor);
            sys.dirty = true;
            Ok(Vec::new())
        }
        "solar_add" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let peak_units: u64 = next_num(&mut parts, "peak_units")?;
            ensure_end(&mut parts)?;
            if peak_units == 0 || sys.renewables.contains_key(&id) {
                return Err("光伏机组编号重复或峰值功率必须大于 0".into());
            }
            sys.renewables
                .insert(id, RenewableUnit::Solar { peak_units });
            sys.dirty = true;
            Ok(Vec::new())
        }
        "river_add" | "generator_add" => {
            let id: u32 = next_num(&mut parts, "id")?;
            if sys.renewables.contains_key(&id) {
                return Err("发电机编号重复".into());
            }
            let unit = if op == "river_add" {
                let per_cell = next_num(&mut parts, "per_cell")?;
                let flow = next_num(&mut parts, "flow")?;
                if per_cell == 0 || flow > 9 {
                    return Err("水轮参数非法".into());
                }
                RenewableUnit::River {
                    per_cell,
                    flow,
                    carry: 0,
                }
            } else {
                let spec = match parts.next() {
                    Some("gas") => mw_thermal::GAS_GEN_T1,
                    Some("liquid") => mw_thermal::FUEL_GEN_T2,
                    _ => return Err("未知燃料发电机".into()),
                };
                RenewableUnit::Fuel {
                    machine: mw_thermal::Generator::new(spec),
                    load: next_num(&mut parts, "load")?,
                }
            };
            ensure_end(&mut parts)?;
            sys.renewables.insert(id, unit);
            sys.dirty = true;
            Ok(Vec::new())
        }
        "generator_fuel" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let fuel = parts.next().and_then(heat_of).ok_or("未知燃料")?;
            let n: u64 = next_num(&mut parts, "count")?;
            ensure_end(&mut parts)?;
            let Some(RenewableUnit::Fuel { machine, .. }) = sys.renewables.get_mut(&id) else {
                return Err("没有该燃料机组".into());
            };
            fuel.heat
                .checked_mul(1000)
                .and_then(|v| v.checked_mul(n))
                .filter(|v| *v > 0)
                .and_then(|v| machine.heat_milli().checked_add(v))
                .ok_or("燃料总量越界")?;
            machine.insert(fuel, n).map_err(|_| "机组不接受该燃料")?;
            sys.dirty = true;
            Ok(machine.heat_milli().to_le_bytes().to_vec())
        }
        "wind_add" => {
            let id: u32 = next_num(&mut parts, "id")?;
            let rated_units: u64 = next_num(&mut parts, "rated_units")?;
            let height: i32 = next_num(&mut parts, "height")?;
            let solid_in_sphere: u32 = next_num(&mut parts, "solid_in_sphere")?;
            ensure_end(&mut parts)?;
            if rated_units == 0 || solid_in_sphere > 100 || sys.renewables.contains_key(&id) {
                return Err("风电机组编号重复或参数超出有效范围".into());
            }
            sys.renewables.insert(
                id,
                RenewableUnit::Wind {
                    rated_units,
                    height,
                    solid_in_sphere,
                    wind_rem: 0,
                },
            );
            sys.dirty = true;
            Ok(Vec::new())
        }
        _ => Err(format!("未知热能命令：{op}")),
    }
}
