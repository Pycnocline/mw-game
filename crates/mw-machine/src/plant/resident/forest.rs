//! 无储能且每棵树至多一个电源。只复用全体都能原位续批的分配。
use super::{Page, PageExecutor, Plant};
use mw_power::{Allocation, FuelWindow, LoadReq};
use std::sync::Arc;

pub(super) struct Forest {
    fuel: Option<FuelWindow>,
    starts: Option<Vec<u64>>,
}

impl Forest {
    pub(super) fn new(fuel: bool) -> Self {
        Self {
            fuel: fuel.then(FuelWindow::default),
            starts: None,
        }
    }

    pub(super) fn update(
        &mut self,
        p: &mut Plant,
        pages: &[Page],
        pool: &impl PageExecutor,
        ms: u64,
    ) -> Option<usize> {
        let loads: Vec<_> = pages.iter().flat_map(|p| &p.requests).copied().collect();
        let flows = full_forest(p, &loads, pool)?;
        // 此处仍未开工。恰在终点耗尽时也要把整个区间交回逐事件路径。
        if self
            .fuel
            .as_mut()
            .is_some_and(|f| !f.try_advance(&mut p.grid, &flows, ms))
        {
            return None;
        }
        if self.starts.is_none() && loads.iter().any(|r| r.demand != loads[0].demand) {
            self.starts = Some(Vec::new());
        }
        let n = flows.source_out.iter().filter(|&&w| w > 0).count();
        p.flows = flows;
        Some(n)
    }

    pub(super) fn settle(&mut self, p: &mut Plant, ms: u64) -> bool {
        self.fuel
            .as_mut()
            .is_none_or(|f| f.try_advance(&mut p.grid, &p.flows, ms))
    }

    // 一源一机时重排只影响公开的负载表。保留原编号，按在制、待开工两段写出功率。
    // 等功率时所有项完全相同，无须遍历。重排不改电源出力或线路用量。
    pub(super) fn order(&mut self, p: &mut Plant, pages: &[Page], at: Option<u64>) {
        let Some(starts) = &mut self.starts else {
            return;
        };
        starts.clear();
        let mut results = Arc::make_mut(&mut p.flows).loads.iter_mut();
        for page in pages {
            for (power, start) in page.request_order(at) {
                if start {
                    starts.push(power);
                } else {
                    results.next().unwrap().granted = power;
                }
            }
        }
        for (load, &power) in results.zip(starts.iter()) {
            load.granted = power;
        }
    }
}

fn full_forest(
    p: &mut Plant,
    loads: &[LoadReq],
    pool: &impl PageExecutor,
) -> Option<Arc<Allocation>> {
    let spec = p.grid.spec();
    if !spec.links.is_empty() || spec.sources.len() != loads.len() {
        return p.grid.allocate_radial(loads).map(Arc::new);
    }
    // 单根电缆上的电源和机器分别编号，序号可以相同。只接受一源一负载，
    // 用在线分配器核实端口、等级与供给。多个负载共用端口仍须逐事件裁决。
    let mut available = vec![false; spec.nodes];
    for s in &spec.sources {
        let slot = available.get_mut(s.port.node)?;
        if *slot {
            return None;
        }
        *slot = true;
    }
    for req in loads {
        if !std::mem::take(available.get_mut(req.port.node)?) {
            return None;
        }
    }
    let flows = p.dispatch_scheduled(loads, pool);
    (flows.loads.len() == loads.len()
        && flows.loads.iter().zip(loads).all(|(l, req)| {
            l.id == req.id && l.granted == req.demand && l.wait == mw_power::Wait::None
        }))
    .then_some(flows)
}
