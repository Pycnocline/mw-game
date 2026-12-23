//! 区域建造器作业：先在只读视图上规划，再一次提交到宿主的世界、背包与能量。
//!
//! 撤销记录里的“格子版本”取该格改动后的方块编号：现在的方块不等于它，说明别处动过，整条保留。

use super::area_state::{AreaLater, Clip};
use crate::host::{AreaHost, AreaOp, AreaReport, AreaRun, AreaStop, Cell, Pool};
use crate::system::GearSystem;
use mw_gear::tools_area_builder_later::modes::stake_selection;
use mw_gear::tools_area_builder_later::undo::{Change, UndoError, UndoLog};
use mw_gear::tools_area_builder_later::{Builder, Region};
use mw_runtime::coord;
use std::collections::BTreeMap;

/// 区域里的全部格，按 x、y、z 顺序。
pub(crate) fn cells_of(r: &Region) -> impl Iterator<Item = Cell> + '_ {
    (r.min[0]..=r.max[0]).flat_map(move |x| {
        (r.min[1]..=r.max[1]).flat_map(move |y| (r.min[2]..=r.max[2]).map(move |z| [x, y, z]))
    })
}

struct Plan {
    changes: Vec<Change>,
    takes: BTreeMap<u32, u64>,
    gives: BTreeMap<u32, u64>,
    report: AreaReport,
    clip: Option<Clip>,
}

fn usable(b: &Builder, p: Pool) -> u64 {
    b.usable(p.bag, p.net)
}

/// 单格的目标方块；无需改动返回原方块。
fn target(op: AreaOp, before: u32, block: u32, clip: Option<u32>) -> u32 {
    match op {
        AreaOp::Fill if before == 0 => block,
        AreaOp::Clear => 0,
        AreaOp::Replace if before != 0 => block,
        AreaOp::Paste if before == 0 => clip.unwrap_or(0),
        _ => before,
    }
}

fn plan(
    b: &Builder,
    req: &AreaRun,
    r: &Region,
    clip: Option<&Clip>,
    h: &dyn AreaHost,
) -> Result<Plan, String> {
    let total = r.volume();
    if req.op == AreaOp::Copy {
        let blocks = cells_of(r)
            .map(|c| h.block(c).ok_or("区域含未加载的区块"))
            .collect::<Result<Vec<_>, _>>()?;
        let report = AreaReport {
            done: total,
            ..AreaReport::default()
        };
        let clip = Some(Clip {
            dims: r.dims(),
            blocks,
        });
        return Ok(Plan {
            changes: Vec::new(),
            takes: BTreeMap::new(),
            gives: BTreeMap::new(),
            report,
            clip,
        });
    }
    let timed = (b.rate() * req.budget_ms / 1000).min(total);
    let per = b.energy_per_block();
    let mut p = Plan {
        changes: Vec::new(),
        takes: BTreeMap::new(),
        gives: BTreeMap::new(),
        report: AreaReport::default(),
        clip: None,
    };
    let mut energy = h.energy();
    for (i, c) in cells_of(r).enumerate().take(timed as usize) {
        let before = h.block(c).ok_or("区域含未加载的区块")?;
        let k = clip.and_then(|k| k.blocks.get(i).copied());
        let after = target(req.op, before, req.block, k);
        if after != before {
            let left = total - i as u64;
            let stop =
                if after != 0 && usable(b, h.stock(after)) <= *p.takes.get(&after).unwrap_or(&0) {
                    Some(AreaStop::Stock { missing: left })
                } else if before != 0
                    && usable(b, h.room(before)) <= *p.gives.get(&before).unwrap_or(&0)
                {
                    Some(AreaStop::Space { remaining: left })
                } else if energy < per {
                    Some(AreaStop::Energy)
                } else {
                    None
                };
            if stop.is_some() {
                p.report.stop = stop;
                break;
            }
            energy -= per;
            if after != 0 {
                *p.takes.entry(after).or_default() += 1;
            }
            if before != 0 {
                *p.gives.entry(before).or_default() += 1;
            }
            p.changes.push(Change {
                cell: c,
                before,
                after,
                version_before: before,
                version_after: after,
            });
        }
        p.report.done += 1;
    }
    p.report.changed = p.changes.len() as u64;
    p.report.energy_used = p.report.changed * per;
    p.report.elapsed_ms = (p.report.done * 1000).div_ceil(b.rate());
    Ok(p)
}

fn pay(h: &mut dyn AreaHost, link: bool, takes: &BTreeMap<u32, u64>, gives: &BTreeMap<u32, u64>) {
    for (&k, &n) in takes {
        h.take(k, n, link);
    }
    for (&k, &n) in gives {
        h.give(k, n, link);
    }
}

pub(super) fn region_of(a: &AreaLater, corners: Option<[Cell; 2]>) -> Result<Region, String> {
    match corners {
        Some([p, q]) => Ok(Region::from_corners(p, q)),
        None => stake_selection(&a.stakes).ok_or_else(|| "测绘桩必须恰好两根".into()),
    }
}

impl GearSystem {
    /// 在宿主的世界里执行一次区域作业：按真实方块、背包与联网存储扣料退料，并扣能量。
    ///
    /// 出错时世界、背包与能量都不变。复制只更新复制记录；其余操作的实际改动入撤销记录。
    pub fn area_run(
        &mut self,
        req: &AreaRun,
        host: &mut dyn AreaHost,
    ) -> Result<AreaReport, String> {
        let a = &mut self.later.area;
        let b = a.builders.get(&req.id).ok_or("指定建造器不存在")?.clone();
        let mut r = region_of(a, req.corners)?;
        if req.op == AreaOp::Paste {
            let clip = a.clip.as_ref().ok_or("没有可粘贴的复制记录")?;
            let d = clip.dims.map(|v| v as i32 - 1);
            r = Region {
                min: r.min,
                max: [
                    r.min[0] + coord(d[0]),
                    r.min[1] + coord(d[1]),
                    r.min[2] + coord(d[2]),
                ],
            };
        }
        if !r.fits(b.tier) {
            return Err("区域超过该型号的边长上限".into());
        }
        if matches!(req.op, AreaOp::Fill | AreaOp::Replace) && req.block == 0 {
            return Err("放置的方块编号必须大于 0".into());
        }
        let p = plan(&b, req, &r, a.clip.as_ref(), host)?;
        for c in &p.changes {
            host.set_block(c.cell, c.after);
        }
        pay(host, b.link, &p.takes, &p.gives);
        host.spend_energy(p.report.energy_used);
        if p.clip.is_some() {
            a.clip = p.clip;
        }
        a.undo.push(p.changes);
        self.dirty = true;
        Ok(p.report)
    }

    /// 撤销最近一次区域作业：逐格复核方块仍是改动后的样子，并核对背包能退回与收回。
    ///
    /// 任何一项不符都整条保留、什么都不改；能量不退。成功返回还原的格数。
    pub fn area_undo(&mut self, host: &mut dyn AreaHost) -> Result<u32, String> {
        let a = &mut self.later.area;
        let rec = a.undo.records().last().ok_or("没有可撤销的记录")?;
        let link = a.builders.values().any(|b| b.link);
        let (mut takes, mut gives) = (BTreeMap::new(), BTreeMap::new());
        for c in rec {
            if c.before != 0 {
                *takes.entry(c.before).or_insert(0u64) += 1;
            }
            if c.after != 0 {
                *gives.entry(c.after).or_insert(0u64) += 1;
            }
        }
        let pool = |p: Pool| p.bag + if link { p.net } else { 0 };
        if let Some((k, _)) = takes.iter().find(|(k, n)| pool(host.stock(**k)) < **n) {
            return Err(format!("背包里缺少需收回的方块 {k}"));
        }
        if let Some((k, _)) = gives.iter().find(|(k, n)| pool(host.room(**k)) < **n) {
            return Err(format!("背包放不下需退回的方块 {k}"));
        }
        let done = a
            .undo
            .undo(|c| host.block(c).unwrap_or(u32::MAX))
            .map_err(|e| match e {
                UndoError::Nothing => "没有可撤销的记录".to_string(),
                UndoError::Conflict { cell } => format!("格 {cell:?} 已被改动，整条记录保留"),
            })?;
        for c in &done {
            host.set_block(c.cell, c.before);
        }
        pay(host, link, &takes, &gives);
        self.dirty = true;
        Ok(done.len() as u32)
    }
}

/// 撤销记录里的一格：位置、改动前、改动后的方块编号。
type Logged = (Cell, u32, u32);

impl GearSystem {
    /// 最近一条撤销记录；没有记录为空。宿主写日志与撤销前载入区块时用。
    pub fn area_last_record(&self) -> Vec<Logged> {
        let last = self.later.area.undo.records().last();
        last.map(|r| r.iter().map(|c| (c.cell, c.before, c.after)).collect())
            .unwrap_or_default()
    }

    /// 重放日志：按原样记回一条撤销记录，不动世界与背包。
    pub fn area_push_record(&mut self, cells: &[Logged]) {
        let changes = cells.iter().map(|&(cell, before, after)| Change {
            cell,
            before,
            after,
            version_before: before,
            version_after: after,
        });
        self.later.area.undo.push(changes.collect());
        self.dirty = true;
    }

    /// 重放日志：丢掉最近一条撤销记录。
    pub fn area_pop_record(&mut self) {
        let mut left = self.later.area.undo.records().to_vec();
        left.pop();
        self.later.area.undo = UndoLog::from_records(left);
        self.dirty = true;
    }
}
