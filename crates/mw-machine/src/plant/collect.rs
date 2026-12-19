//! Read-only collection. Only powered machines constrain the interval.
use super::parallel::{Cell, Window};
use super::window::Cycle;
use super::{read_lock, Plant, ProductionRow};
use mw_power::{Allocation, LoadReq, PageExecutor, Port, Wait};
use std::sync::OnceLock;

struct Summary {
    first: u64,
    end: u64,
    running_end: usize,
    first_new: usize,
    idle: bool,
    safe: u64,
    common: Common,
}

#[derive(Default)]
struct Common {
    cycle: Option<Cycle>,
    mixed: bool,
}

impl Common {
    fn add(&mut self, cycle: Cycle) {
        self.mixed |= *self.cycle.get_or_insert(cycle) != cycle;
    }
}

const EMPTY: LoadReq = LoadReq {
    id: 0,
    port: Port {
        node: 0,
        tier: 0,
        width: 0,
        seq: 0,
    },
    min_tier: 0,
    demand: 0,
};

impl Summary {
    fn gather(cells: &[Cell], offset: usize, loads: &mut [LoadReq]) -> Option<Self> {
        let mut result = Self {
            first: u64::MAX,
            end: u64::MAX,
            running_end: 0,
            first_new: usize::MAX,
            idle: false,
            safe: u64::MAX,
            common: Common::default(),
        };
        for (i, req) in loads.iter_mut().enumerate() {
            let index = offset + i;
            let cell = &cells[index];
            let m = read_lock(cell);
            let Some(r) = m.request_window(index)? else {
                result.idle = true;
                continue;
            };
            *req = r.load;
            result.common.add(r.cycle);
            if r.running {
                result.running_end = index + 1;
            } else {
                result.first_new = result.first_new.min(index);
            }
            result.first = result.first.min(r.first_ms);
            result.end = result.end.min(r.boundary_ms);
            result.safe = result.safe.min((u64::MAX - m.energy_used) / req.demand);
        }
        Some(result)
    }
}

pub(super) enum Network {
    Star,
    Radial,
    Mesh(Option<mw_power::Ring>),
}

pub(super) struct Plan {
    pub(super) rows: Option<(Vec<ProductionRow>, bool)>,
    pub(super) network: Network,
    pub(super) flows: Allocation,
    pub(super) window: Window,
    pub(super) idle: Option<Vec<bool>>,
}

impl Plant {
    pub(super) fn plan(&mut self, pool: &impl PageExecutor, size: usize) -> Option<Plan> {
        let cells = &self.parallel.cells;
        let mut pages = Vec::new();
        let (mut loads, prepared, rows) = if let Some(batch) = self.parallel.admission.take() {
            (
                batch.loads,
                Some(batch.window),
                Some((batch.rows, batch.extra_stock)),
            )
        } else {
            let mut loads = vec![EMPTY; cells.len()];
            pages.resize_with(cells.len().div_ceil(size), OnceLock::new);
            pool.for_each(&mut loads, size, |start, slice| {
                let page = Summary::gather(cells, start, slice);
                let _ = pages[start / size].set(page);
            });
            (loads, None, None)
        };
        let mut running_end = 0;
        let mut first_new = usize::MAX;
        let mut has_idle = false;
        for p in &pages {
            let page = p.get()?.as_ref()?;
            running_end = running_end.max(page.running_end);
            first_new = first_new.min(page.first_new);
            has_idle |= page.idle;
        }
        if cells.len() == self.next_id {
            self.parallel.confirm_sites(&loads);
        }
        let cells = &self.parallel.cells;
        let idle = has_idle.then(|| {
            let mask = loads.iter().map(|l| l.demand == 0).collect::<Vec<_>>();
            loads.retain(|l| l.demand != 0);
            for (i, req) in loads.iter_mut().enumerate() {
                req.id = i;
            }
            mask
        });
        let spec = self.grid.spec();
        let (flows, network) = if let Some(star) = self.grid.allocate_star(&loads, pool, size) {
            (star, Network::Star)
        } else {
            let eligible = self.allocator.supports_mesh_windows()
                && spec.links.len() >= spec.nodes.saturating_sub(2)
                && (spec.sources.len() == 1
                    || (self.allocator.supports_multi_source_windows()
                        && running_end <= first_new));
            if let Some((flows, ring)) = eligible.then(|| self.grid.allocate_mesh(&loads)).flatten()
            {
                (flows, Network::Mesh(ring))
            } else {
                (self.grid.allocate_radial(&loads)?, Network::Radial)
            }
        };
        let granted = if matches!(network, Network::Radial) {
            loads.len()
        } else {
            let q = loads.first().map_or(1, |req| req.demand);
            let total = flows
                .source_out
                .iter()
                .copied()
                .try_fold(0_u64, u64::checked_add)?;
            usize::try_from(total / q).ok()?
        };
        let mut limit = cells.len();
        if granted < loads.len() {
            // Only a fully granted prefix followed by source shortage is invariant
            // under prioritising running batches. Branch contention needs a new solve.
            if flows.loads[granted].wait != Wait::SourceShort {
                return None;
            }
            limit = idle.as_ref().map_or(granted, |mask| {
                mask.iter()
                    .enumerate()
                    .filter(|(_, x)| !**x)
                    .nth(granted)
                    .unwrap()
                    .0
            });
            if running_end > limit {
                return None;
            }
        }
        let mut end = u64::MAX;
        let mut first = u64::MAX;
        let mut safe = u64::MAX;
        let mut common = Common::default();
        // 注册时证明每台边界一致，任意非空获电前缀均可复用。
        // 零获电时只有电网事件可缩短窗口，不能套用未获电机器的约束。
        if let Some(w) = prepared.filter(|_| limit != 0) {
            end = w.left;
            first = w.first;
            safe = w.safe;
            common.cycle = w.common;
        }
        for (index, p) in pages.into_iter().take(limit.div_ceil(size)).enumerate() {
            let start = index * size;
            let page = if start.saturating_add(size).min(cells.len()) <= limit {
                p.into_inner()??
            } else {
                // Only the page containing the power cut needs a partial reduction.
                Summary::gather(cells, start, &mut vec![EMPTY; limit - start])?
            };
            end = end.min(page.end);
            first = first.min(page.first);
            safe = safe.min(page.safe);
            common.mixed |= page.common.mixed;
            if let Some(cycle) = page.common.cycle {
                common.add(cycle);
            }
        }
        // Multi-source routes depend on the exact ordering of the powered
        // prefix. Staggered renewals can place later running loads first.
        if matches!(network, Network::Mesh(_)) && flows.source_out.len() > 1 && common.mixed {
            return None;
        }
        if let Some(dt) = self.grid.next_event_ms(&flows) {
            end = end.min(dt);
        }
        Some(Plan {
            rows,
            network,
            flows,
            window: Window {
                common: if common.mixed { None } else { common.cycle },
                limit,
                left: end,
                safe,
                first,
            },
            idle,
        })
    }
}
