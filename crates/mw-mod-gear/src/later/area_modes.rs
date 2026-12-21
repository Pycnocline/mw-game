//! 区域建造器的移动、铺线与机器配置复制，都落在宿主的真实世界上。

use super::area_run::region_of;
use crate::host::{
    AreaHost, AreaOp, AreaReport, AreaRun, Cell, MachineSettings, RouteCell, RouteReport,
    RouteShape, ROUTE_CELL_CAP,
};
use crate::system::GearSystem;
use mw_gear::tools_area_builder_later::modes::{plan_move, plan_route, Shape};
use mw_gear::tools_area_builder_later::undo::Change;

fn sum(a: AreaReport, b: AreaReport) -> AreaReport {
    AreaReport {
        done: a.done + b.done,
        changed: a.changed + b.changed,
        energy_used: a.energy_used + b.energy_used,
        elapsed_ms: a.elapsed_ms + b.elapsed_ms,
        stop: b.stop.or(a.stop),
    }
}

fn shape_of(s: Shape) -> RouteShape {
    match s {
        Shape::End => RouteShape::End,
        Shape::Straight => RouteShape::Straight,
        Shape::Corner => RouteShape::Corner,
    }
}

impl GearSystem {
    /// 把选区平移 `offset`：先记下方块，原处清除，再在新处放置；各占一条撤销记录。
    ///
    /// 预算必须够一次做完整个选区；原处清除中途缺空间或能量时不再放置，已清除的部分可撤销。
    /// 复制记录不受影响。
    pub fn area_move(
        &mut self,
        id: u32,
        corners: Option<[Cell; 2]>,
        offset: Cell,
        budget_ms: u64,
        host: &mut dyn AreaHost,
    ) -> Result<AreaReport, String> {
        let a = &self.later.area;
        let b = a.builders.get(&id).ok_or("指定建造器不存在")?;
        let from = region_of(a, corners)?;
        let mv = plan_move(from, offset, b.energy_per_block());
        let total = from.volume();
        if b.rate() * budget_ms / 1000 < total {
            return Err("预算不够一次移动整个选区".into());
        }
        let run = |op, c: Option<[Cell; 2]>| AreaRun {
            id,
            op,
            corners: c,
            block: 0,
            budget_ms,
        };
        let saved = self.later.area.clip.clone();
        let out = (|| {
            let r = [from.min, from.max];
            self.area_run(&run(AreaOp::Copy, Some(r)), host)?;
            let cleared = self.area_run(&run(AreaOp::Clear, Some(r)), host)?;
            if cleared.stop.is_some() {
                return Ok(cleared);
            }
            let anchor = [mv.to.min, mv.to.min];
            let placed = self.area_run(&run(AreaOp::Paste, Some(anchor)), host)?;
            Ok(sum(cleared, placed))
        })();
        self.later.area.clip = saved;
        out
    }

    /// 沿折线路点铺 `block`，每格耗料 1。遇到已有方块、缺料或缺能量就停在当前位置。
    ///
    /// 路点两两之间须沿同一根轴；路径格数不超过 [`ROUTE_CELL_CAP`]；含未加载区块整单拒绝。
    pub fn area_route(
        &mut self,
        id: u32,
        waypoints: &[Cell],
        block: u32,
        host: &mut dyn AreaHost,
    ) -> Result<RouteReport, String> {
        let b = self
            .later
            .area
            .builders
            .get(&id)
            .ok_or("指定建造器不存在")?
            .clone();
        if block == 0 {
            return Err("放置的方块编号必须大于 0".into());
        }
        let span: u64 = waypoints
            .windows(2)
            .flat_map(|w| (0..3).map(move |i| w[0][i].abs_diff(w[1][i]) as u64))
            .sum();
        if span >= ROUTE_CELL_CAP {
            return Err("铺线路径过长".into());
        }
        let path = plan_route(waypoints, u64::MAX, 0).ok_or("路点之间须沿同一根轴")?;
        let mut free = 0u64;
        for c in &path.placed {
            match host.block(c.pos).ok_or("路径含未加载的区块")? {
                0 => free += 1,
                _ => break,
            }
        }
        let per = b.energy_per_block();
        let by_energy = host.energy().checked_div(per).unwrap_or(u64::MAX);
        let stock = b.usable(host.stock(block).bag, host.stock(block).net);
        let cap = free.min(stock).min(by_energy);
        let plan = plan_route(waypoints, cap, per).ok_or("路点之间须沿同一根轴")?;
        let n = plan.placed.len() as u64;
        let changes: Vec<Change> = plan
            .placed
            .iter()
            .map(|c| Change {
                cell: c.pos,
                before: 0,
                after: block,
                version_before: 0,
                version_after: block,
            })
            .collect();
        for c in &changes {
            host.set_block(c.cell, block);
        }
        host.take(block, n, b.link);
        host.spend_energy(plan.energy);
        self.later.area.undo.push(changes);
        self.dirty = true;
        Ok(RouteReport {
            placed: plan
                .placed
                .iter()
                .map(|c| RouteCell {
                    pos: c.pos,
                    shape: shape_of(c.shape),
                    links: c.links,
                })
                .collect(),
            stopped_at: plan.stopped_at,
            energy_used: plan.energy,
        })
    }

    /// 复制一台机器的配置（只含六面设置、档位与过滤），原机器不受影响。
    pub fn area_config_copy(
        &mut self,
        cell: Cell,
        host: &dyn AreaHost,
    ) -> Result<MachineSettings, String> {
        let m = host.machine(cell).ok_or("该格没有机器")?;
        self.later.area.config = Some(m.clone());
        self.dirty = true;
        Ok(m)
    }

    /// 把复制的配置写到另一台机器上：只改配置，不动它的内部物品、进度和预留。
    pub fn area_config_paste(&mut self, cell: Cell, host: &mut dyn AreaHost) -> Result<(), String> {
        let c = self
            .later
            .area
            .config
            .as_ref()
            .ok_or("没有可粘贴的机器配置")?;
        if host.machine(cell).is_none() || !host.set_machine(cell, c) {
            return Err("该格没有机器".into());
        }
        Ok(())
    }
}
