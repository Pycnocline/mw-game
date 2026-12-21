//! 区域建造器后期：升级件、五种操作、撤销、卷尺与测绘桩。

use super::area_state::{AreaLater, Clip, LEDGER_CAP, UPGRADES};
use crate::commands::{ensure_end, next_num, Parts};
use crate::system::GearSystem;
use mw_gear::tools_area_builder_later::modes::{measure, stake_selection};
use mw_gear::tools_area_builder_later::undo::{Change, UndoError};
use mw_gear::tools_area_builder_later::{
    advance, Builder, Cell, Limits, Op, Outcome, Region, Stop, Tier, UpgradeError,
};

pub(crate) use super::area_state::view as area_view;
pub use super::area_state::{AreaBuilderView, AreaLaterView};

const OPS: [&str; 9] = [
    "area_build",
    "area_upgrade",
    "area_link",
    "area_run",
    "area_undo",
    "area_measure",
    "area_stake",
    "area_stake_clear",
    "area_cell",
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

/// 区域参数：六个坐标，或写 `stakes` 取测绘桩选区。
fn region(a: &AreaLater, parts: &mut Parts<'_>) -> Result<Region, String> {
    let first = parts.clone().next().ok_or("缺少区域")?;
    if first == "stakes" {
        parts.next();
        return stake_selection(&a.stakes).ok_or_else(|| "测绘桩必须恰好两根".into());
    }
    let (p, q) = (cell(parts)?, cell(parts)?);
    Ok(Region::from_corners(p, q))
}

/// 区域里的全部格，按 x、y、z 顺序。
fn cells_of(r: &Region) -> impl Iterator<Item = Cell> + '_ {
    (r.min[0]..=r.max[0]).flat_map(move |x| {
        (r.min[1]..=r.max[1]).flat_map(move |y| (r.min[2]..=r.max[2]).map(move |z| [x, y, z]))
    })
}

fn stop_bytes(o: &Outcome) -> Vec<u8> {
    let mut out = o.done.to_le_bytes().to_vec();
    out.extend(o.energy_used.to_le_bytes());
    out.extend(o.elapsed_ms.to_le_bytes());
    let (tag, detail) = match o.stop {
        None => (0u8, 0),
        Some(Stop::Stock { missing }) => (1, missing),
        Some(Stop::Space { remaining }) => (2, remaining),
        Some(Stop::Energy) => (3, 0),
    };
    out.push(tag);
    out.extend(detail.to_le_bytes());
    out
}

fn run(a: &mut AreaLater, parts: &mut Parts<'_>) -> Result<Vec<u8>, String> {
    let id: u32 = next_num(parts, "id")?;
    let op = match parts.next().ok_or("缺少操作")? {
        "fill" => Op::Fill,
        "clear" => Op::Clear,
        "replace" => Op::Replace,
        "copy" => Op::Copy,
        "paste" => Op::Paste,
        other => return Err(format!("未知操作：{other}")),
    };
    let mut r = region(a, parts)?;
    let block: u32 = next_num(parts, "block")?;
    let budget: u64 = next_num(parts, "budget_ms")?;
    let (stock, space): (u64, u64) = (next_num(parts, "stock")?, next_num(parts, "space")?);
    let (net_stock, net_space): (u64, u64) =
        (next_num(parts, "net_stock")?, next_num(parts, "net_space")?);
    let energy: u64 = next_num(parts, "energy")?;
    ensure_end(parts)?;
    let b = a.builders.get(&id).ok_or("指定建造器不存在")?.clone();
    if op == Op::Paste {
        let clip = a.clip.as_ref().ok_or("没有可粘贴的复制记录")?;
        let d = clip.dims.map(|v| v as i32 - 1);
        r = Region {
            min: r.min,
            max: [r.min[0] + d[0], r.min[1] + d[1], r.min[2] + d[2]],
        };
    }
    if !r.fits(b.tier) {
        return Err("区域超过该型号的边长上限".into());
    }
    if matches!(op, Op::Fill | Op::Replace) && block == 0 {
        return Err("放置的方块编号必须大于 0".into());
    }
    if op == Op::Copy && r.volume() > LEDGER_CAP as u64 {
        return Err("复制区域超过账本容量".into());
    }
    let lim = Limits {
        stock: b.usable(stock, net_stock),
        space: b.usable(space, net_space),
        energy,
    };
    let o = advance(&b, op, &r, lim, budget);
    if o.done > LEDGER_CAP as u64 {
        return Err("单次作业超过账本容量，世界宿主未接入".into());
    }
    let blocks_of = |c: Cell, a: &AreaLater| a.world.get(&c).map_or(0, |v| v.0);
    match op {
        Op::Copy => {
            let blocks = cells_of(&r).map(|c| blocks_of(c, a)).collect();
            a.clip = Some(Clip {
                dims: r.dims(),
                blocks,
            });
        }
        _ => {
            let clip = a.clip.clone();
            let mut changes = Vec::new();
            let mut staged = a.world.clone();
            for (i, c) in cells_of(&r).take(o.done as usize).enumerate() {
                let after = match op {
                    Op::Fill | Op::Replace => block,
                    Op::Paste => clip.as_ref().map_or(0, |k| k.blocks[i]),
                    _ => 0,
                };
                let (before, v) = staged.get(&c).copied().unwrap_or((0, 0));
                if before == after {
                    continue;
                }
                changes.push(Change {
                    cell: c,
                    before,
                    after,
                    version_before: v,
                    version_after: v + 1,
                });
                if after == 0 && v == 0 {
                    staged.remove(&c);
                } else {
                    staged.insert(c, (after, v + 1));
                }
            }
            if staged.len() > LEDGER_CAP {
                return Err("格子账本已满，世界宿主未接入".into());
            }
            a.world = staged;
            a.undo.push(changes);
        }
    }
    Ok(stop_bytes(&o))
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
        "area_run" => run(a, parts)?,
        "area_undo" => {
            ensure_end(parts)?;
            let w = &a.world;
            let done = a
                .undo
                .undo(|c| w.get(&c).map_or(0, |v| v.1))
                .map_err(|e| match e {
                    UndoError::Nothing => "没有可撤销的记录".to_string(),
                    UndoError::Conflict { cell } => format!("格 {cell:?} 的版本已变，整条记录保留"),
                })?;
            for c in &done {
                if c.before == 0 && c.version_before == 0 {
                    a.world.remove(&c.cell);
                } else {
                    a.world.insert(c.cell, (c.before, c.version_before));
                }
            }
            (done.len() as u32).to_le_bytes().to_vec()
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
        "area_stake_clear" => {
            ensure_end(parts)?;
            a.stakes.clear();
            Vec::new()
        }
        _ => {
            // 宿主代写一格（模拟别处的改动）：方块编号与版本加一。
            let c = cell(parts)?;
            let block: u32 = next_num(parts, "block")?;
            ensure_end(parts)?;
            let (_, v) = a.world.get(&c).copied().unwrap_or((0, 0));
            a.world.insert(c, (block, v + 1));
            if a.world.len() > LEDGER_CAP {
                return Err("格子账本已满，世界宿主未接入".into());
            }
            Vec::new()
        }
    };
    sys.dirty = true;
    Ok(out)
}
