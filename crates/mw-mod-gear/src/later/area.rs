//! 区域建造器后期：型号、升级件、卷尺与测绘桩命令。作业与撤销要读写世界，见 `area_run.rs`。

use super::area_state::UPGRADES;
use crate::commands::{ensure_end, next_num, Parts};
use crate::system::GearSystem;
use mw_gear::tools_area_builder_later::modes::measure;
use mw_gear::tools_area_builder_later::{Builder, Cell, Tier, UpgradeError};

pub(crate) use super::area_state::view as area_view;
pub use super::area_state::{AreaBuilderView, AreaLaterView};

const OPS: [&str; 6] = [
    "area_build",
    "area_upgrade",
    "area_link",
    "area_measure",
    "area_stake",
    "area_stake_clear",
];

pub(crate) fn handles(op: &str) -> bool {
    OPS.contains(&op)
}

fn cell(parts: &mut Parts<'_>) -> Result<Cell, String> {
    Ok([
        next_num(parts, "x")?,
        next_num(parts, "y")?,
        next_num(parts, "z")?,
    ])
}

pub(crate) fn exec(
    sys: &mut GearSystem,
    now_ms: u64,
    op: &str,
    parts: &mut Parts<'_>,
) -> Result<Vec<u8>, String> {
    let a = &mut sys.later.area;
    let out = match op {
        "area_build" => {
            let id: u32 = next_num(parts, "id")?;
            let tier = match parts.next().ok_or("缺少型号")? {
                "l1" => Tier::L1,
                "l2" => Tier::L2,
                "l3" => Tier::L3,
                other => return Err(format!("未知型号：{other}")),
            };
            ensure_end(parts)?;
            if a.builders.contains_key(&id) {
                return Err("建造器编号已存在".into());
            }
            a.builders.insert(id, Builder::new(tier));
            Vec::new()
        }
        "area_upgrade" | "area_link" => {
            let id: u32 = next_num(parts, "id")?;
            let b = a.builders.get_mut(&id).ok_or("指定建造器不存在")?;
            if op == "area_link" {
                b.link = next_num::<u8>(parts, "on")? == 1;
            } else {
                let k = parts.next().ok_or("缺少升级件")?;
                let up = UPGRADES
                    .iter()
                    .find(|(_, n)| *n == k)
                    .ok_or("未知升级件")?
                    .0;
                b.install(up).map_err(|e| match e {
                    UpgradeError::SlotsFull => "升级件槽已满".to_string(),
                    UpgradeError::Duplicate => "同种升级件不叠加".to_string(),
                })?;
            }
            ensure_end(parts)?;
            Vec::new()
        }
        "area_measure" => {
            let (p, q) = (cell(parts)?, cell(parts)?);
            ensure_end(parts)?;
            let m = measure(p, q);
            a.dotted = Some(now_ms);
            format!("dist={:?};size={:?};vol={}", m.distance, m.size, m.volume).into_bytes()
        }
        "area_stake" => {
            let c = cell(parts)?;
            ensure_end(parts)?;
            a.stakes.push(c);
            Vec::new()
        }
        _ => {
            ensure_end(parts)?;
            a.stakes.clear();
            Vec::new()
        }
    };
    sys.dirty = true;
    Ok(out)
}
