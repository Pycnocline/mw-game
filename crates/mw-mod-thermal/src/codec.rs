//! 热能与可再生发电系统二进制存档编码与解码。

use crate::system::{BoilerUnit, RenewableUnit, ThermalSystem, TurbineUnit};
use mw_runtime::{Reader, Writer};
use mw_thermal::{Boiler, Turbine, TurbineLimit};
use std::collections::BTreeMap;

fn limit_to_code(limit: TurbineLimit) -> u32 {
    match limit {
        TurbineLimit::None => 0,
        TurbineLimit::Load => 1,
        TurbineLimit::PortCap => 2,
        TurbineLimit::Steam => 3,
        TurbineLimit::CondensateFull => 4,
    }
}

fn code_to_limit(code: u32) -> Result<TurbineLimit, String> {
    match code {
        0 => Ok(TurbineLimit::None),
        1 => Ok(TurbineLimit::Load),
        2 => Ok(TurbineLimit::PortCap),
        3 => Ok(TurbineLimit::Steam),
        4 => Ok(TurbineLimit::CondensateFull),
        _ => Err(format!("汽轮机限制状态编号非法：{code}")),
    }
}

pub(crate) fn save_state(sys: &ThermalSystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(sys.now_ms)
        .u64(sys.total_steam_ml)
        .u64(sys.total_energy_mu)
        .u32(u32::from(sys.dirty));

    w.u32(sys.boilers.len() as u32);
    for (&id, u) in &sys.boilers {
        w.u32(id)
            .u32(u.boxes)
            .bytes(&u.boiler.encode())
            .u64(u.steam_cap_ml)
            .u64(u.steam_ml)
            .u64(u.water_ml_s)
            .u64(u.steam_wanted_ml_s)
            .u64(u.fuel_mheat);
    }

    w.u32(sys.turbines.len() as u32);
    for (&id, u) in &sys.turbines {
        w.u32(id).bytes(&u.turbine.encode());
        match u.boiler_id {
            Some(bid) => w.u32(1).u32(bid),
            None => w.u32(0),
        };
        w.u64(u.steam_tank_ml)
            .u64(u.valve_ml_s)
            .u64(u.load_units_s)
            .u64(u.port_cap)
            .u32(limit_to_code(u.last_limit));
    }

    w.u32(sys.renewables.len() as u32);
    for (&id, u) in &sys.renewables {
        w.u32(id);
        match u {
            RenewableUnit::River {
                per_cell,
                flow,
                carry,
            } => w.u32(2).u64(*per_cell).u32(*flow).u64(*carry),
            RenewableUnit::Fuel { machine, load } => w.u32(3).bytes(&machine.encode()).u64(*load),
            RenewableUnit::Solar { peak_units } => w.u32(0).u64(*peak_units),
            RenewableUnit::Wind {
                rated_units,
                height,
                solid_in_sphere,
                wind_rem,
            } => w
                .u32(1)
                .u64(*rated_units)
                .u32(*height as u32)
                .u32(*solid_in_sphere)
                .u64(*wind_rem),
        };
    }
    w.finish()
}

pub(crate) fn restore_state(
    expected_version: u32,
    version: u32,
    bytes: &[u8],
) -> Result<ThermalSystem, String> {
    if version != expected_version {
        return Err(format!("不支持的热能系统版本 {version}"));
    }
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let total_steam_ml = r.u64()?;
    let total_energy_mu = r.u64()?;
    let dirty_flag = r.u32()?;
    if dirty_flag > 1 {
        return Err("热能存档脏标记非法".into());
    }

    let b_len = r.u32()? as usize;
    let mut boilers = BTreeMap::new();
    for _ in 0..b_len {
        let id = r.u32()?;
        let boxes = r.u32()?;
        let boiler = Boiler::decode(r.bytes()?).map_err(|e| format!("锅炉状态解码失败：{e:?}"))?;
        let steam_cap_ml = r.u64()?;
        let steam_ml = r.u64()?;
        let water_ml_s = r.u64()?;
        let steam_wanted_ml_s = r.u64()?;
        let fuel_mheat = r.u64()?;
        if !(1..=9).contains(&boxes) || steam_cap_ml == 0 {
            return Err("锅炉存档参数非法".into());
        }
        boilers.insert(
            id,
            BoilerUnit {
                boxes,
                boiler,
                steam_cap_ml,
                steam_ml,
                water_ml_s,
                steam_wanted_ml_s,
                fuel_mheat,
            },
        );
    }

    let t_len = r.u32()? as usize;
    let mut turbines = BTreeMap::new();
    for _ in 0..t_len {
        let id = r.u32()?;
        let turbine =
            Turbine::decode(r.bytes()?).map_err(|e| format!("汽轮机状态解码失败：{e:?}"))?;
        let boiler_id = match r.u32()? {
            0 => None,
            1 => Some(r.u32()?),
            _ => return Err("汽轮机锅炉关联标记非法".into()),
        };
        let steam_tank_ml = r.u64()?;
        let valve_ml_s = r.u64()?;
        let load_units_s = r.u64()?;
        let port_cap = r.u64()?;
        let last_limit = code_to_limit(r.u32()?)?;
        turbines.insert(
            id,
            TurbineUnit {
                turbine,
                boiler_id,
                steam_tank_ml,
                valve_ml_s,
                load_units_s,
                port_cap,
                last_limit,
            },
        );
    }

    let r_len = r.u32()? as usize;
    let mut renewables = BTreeMap::new();
    for _ in 0..r_len {
        let id = r.u32()?;
        let unit = match r.u32()? {
            0 => RenewableUnit::Solar {
                peak_units: r.u64()?,
            },
            1 => {
                let rated_units = r.u64()?;
                let height = r.u32()? as i32;
                let solid_in_sphere = r.u32()?;
                let wind_rem = r.u64()?;
                if solid_in_sphere > 100 || wind_rem >= 100 {
                    return Err("风电机组存档参数非法".into());
                }
                RenewableUnit::Wind {
                    rated_units,
                    height,
                    solid_in_sphere,
                    wind_rem,
                }
            }
            2 => {
                let (per_cell, flow, carry) = (r.u64()?, r.u32()?, r.u64()?);
                if per_cell == 0 || flow > 9 || carry >= 100 {
                    return Err("水轮参数非法".into());
                }
                RenewableUnit::River {
                    per_cell,
                    flow,
                    carry,
                }
            }
            3 => RenewableUnit::Fuel {
                machine: mw_thermal::Generator::decode(r.bytes()?)
                    .map_err(|_| "燃料机组数据非法")?,
                load: r.u64()?,
            },
            _ => return Err("机组类型非法".into()),
        };
        renewables.insert(id, unit);
    }
    if !r.is_empty() {
        return Err("热能存档存在多余字节".into());
    }

    Ok(ThermalSystem {
        now_ms,
        total_steam_ml,
        total_energy_mu,
        dirty: dirty_flag == 1,
        boilers,
        turbines,
        renewables,
    })
}
