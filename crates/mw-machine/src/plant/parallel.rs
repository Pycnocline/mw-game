//! One electrical decision for the whole grid, independent machine pages thereafter.
use super::admission::Admission;
use super::collect::Network;
use super::dense::Dense;
use super::rewire::Wiring;
use super::{write_lock, Machine, Plant, ProductionRow};
use mw_power::{PageExecutor, Wait};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

/// Per-call counters. No timings or scheduler state enter the simulation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParallelStats {
    /// Accepted equal-power star allocations.
    pub star_solves: u64,
    /// Full-supply decisions for one or more radial networks.
    pub radial_solves: u64,
    /// Full stable shortest-path decisions, excluding local ring reroutes.
    pub mesh_solves: u64,
    /// Delegations to the original event driver.
    pub fallback_solves: u64,
    /// Time beyond the first potential batch completion in certified intervals.
    pub skipped_ms: u64,
    /// Number of interval advances committed to compact machine rows.
    pub dense_steps: u64,
}

pub(super) type Cell = Arc<RwLock<Machine>>;

#[derive(Default)]
pub(super) struct Parallel {
    // Ascending stable IDs. Cleared on removal, reconstructed once, never serialized.
    pub(super) cells: Vec<Cell>,
    pub(super) window: Option<Window>,
    pub(super) wiring: Option<Wiring>,
    pub(super) sites: Option<super::rewire::Sites>,
    pub(super) exchange: super::exchange::Exchange,
    // Populated only by hosts that explicitly bind physical terminals.
    pub(super) nodes: Vec<Option<usize>>,
    pub(super) bound: Option<std::sync::Weak<[(usize, usize)]>>,
    pub(super) dense: Option<Dense>,
    pub(super) admission: Option<Admission>,
    exposed: AtomicBool,
}

#[derive(Clone, Copy)]
pub(super) struct Window {
    pub(super) common: Option<super::window::Cycle>,
    pub(super) limit: usize,
    pub(super) left: u64,
    pub(super) first: u64,
    pub(super) safe: u64,
}

impl Parallel {
    pub(super) fn isolated(&self) -> bool {
        !self.exposed()
            && (self.admission.is_some() || self.window.is_some() || self.dense.is_some())
    }

    pub(super) fn snapshot(&self, items: (u32, u32)) -> Option<&[ProductionRow]> {
        if self.exposed() {
            return None;
        }
        if let Some(batch) = &self.admission {
            return (batch.window.common?.items() == items).then_some(&batch.rows);
        }
        self.dense.as_ref()?.snapshot(items)
    }

    pub(super) fn add(&mut self, mut machine: Machine, old_len: usize, id: usize) -> Cell {
        self.sites = None;
        let previous = self.admission.take();
        self.invalidate();
        self.admission = Admission::append(previous, &mut machine, id);
        let cell = Arc::new(RwLock::new(machine));
        if self.cells.len() == old_len {
            self.cells.push(Arc::clone(&cell));
        }
        cell
    }

    pub(super) fn removed(&mut self) {
        self.invalidate();
        self.cells.clear();
        self.nodes.clear();
        self.sites = None;
    }

    // A face can outlive the call and mutate its inventory at any time.
    pub(super) fn expose(&self) {
        self.exposed.store(true, Ordering::Release);
    }

    pub(super) fn exposed(&self) -> bool {
        self.exposed.load(Ordering::Acquire)
    }

    pub(super) fn cached_node(&self, id: usize) -> Option<usize> {
        if self.exposed() {
            return None;
        }
        self.nodes.get(id).copied().flatten()
    }

    pub(super) fn publish(&self, id: usize) {
        if let Some(rows) = &self.dense {
            rows.publish(id, &self.cells);
        }
    }

    // Returning a borrowed grid invalidates future power grants, but not
    // production that has already been committed at this clock instant.
    pub(super) fn grid_changed(&mut self) {
        self.exchange = Default::default();
        self.window = None;
        self.wiring = None;
    }

    fn prepare_dispatch(&mut self, pool: &impl PageExecutor, size: usize) {
        self.exchange = Default::default();
        if self.window.is_none() {
            self.wiring = None;
            if let Some(dense) = self.dense.take() {
                // Private machines only. A re-solve must see the latest orders.
                pool.for_each(&mut self.cells, size, |start, cells| {
                    dense.flush(start, cells);
                });
            }
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.bound = None;
        self.admission = None;
        if let Some(rows) = self.dense.take() {
            rows.flush(0, &self.cells);
        }
        self.grid_changed();
    }
}

impl Plant {
    fn private_machines(&mut self) -> bool {
        if !*self.parallel.exposed.get_mut() {
            return true;
        }
        // Drop our extra references. get_mut proves there are no outstanding
        // strong OR weak handles, even if a face is concurrently being dropped.
        self.parallel.removed();
        if self
            .machines
            .values_mut()
            .any(|arc| Arc::get_mut(arc).is_none())
        {
            return false;
        }
        *self.parallel.exposed.get_mut() = false;
        true
    }

    /// Advance a shared grid with the caller's worker budget. Unsupported consumers,
    /// topology or priority changes run through the unmodified event driver.
    pub fn advance_parallel(
        &mut self,
        target_ms: u64,
        pool: &impl PageExecutor,
        page_size: usize,
    ) -> Result<ParallelStats, &'static str> {
        if target_ms < self.now || page_size == 0 {
            return Err("invalid target or page size");
        }
        let mut stats = ParallelStats::default();
        if !self.clients.is_empty()
            || !self.allocator.supports_flow_windows()
            || !self.private_machines()
        {
            self.advance_to(target_ms)?;
            stats.fallback_solves += 1;
            return Ok(stats);
        }
        self.parallel.prepare_dispatch(pool, page_size);
        if self.parallel.cells.len() != self.machines.len() {
            self.parallel.cells = self.machines.values().cloned().collect();
        }
        loop {
            let (mut window, mut plan) = match self.parallel.window {
                Some(w) => (w, None),
                None => {
                    let Some(plan) = self.plan(pool, page_size) else {
                        self.advance_to(target_ms)?;
                        stats.fallback_solves += 1;
                        return Ok(stats);
                    };
                    match &plan.network {
                        Network::Star => stats.star_solves += 1,
                        Network::Radial => stats.radial_solves += 1,
                        Network::Mesh(_) => stats.mesh_solves += 1,
                    }
                    (plan.window, Some(plan))
                }
            };
            if plan.is_none() && target_ms == self.now {
                self.parallel
                    .publish_lines(lines(&mut self.flows), pool, page_size)?;
                return Ok(stats);
            }
            if window.left == 0 {
                return Err("machine sequence exhausted");
            }
            let dt = (target_ms - self.now).min(window.left);
            if dt > window.safe {
                return Err("machine energy counter exhausted");
            }
            let boundary = dt == window.left;
            let shared = window.common.as_mut().map(|c| c.step(dt, boundary));
            let state = &mut self.parallel;
            if boundary || shared.is_none() || state.dense.is_none() {
                state.publish_lines(lines(&mut self.flows), pool, page_size)?;
            }
            if let Some(d) = shared.filter(|_| !boundary) {
                if state.dense.is_some() {
                    state.step_dense(d, lines(&mut self.flows), pool, page_size)?;
                    stats.dense_steps += 1;
                } else if plan.as_ref().is_some_and(|p| p.idle.is_none())
                    && state.cells.len() == self.next_id
                {
                    state.dense = Some(Dense::start(
                        &state.cells,
                        plan.as_mut().and_then(|p| p.rows.take()),
                        window.limit,
                        d,
                        pool,
                        page_size,
                    ));
                }
            }
            if state.dense.is_none() || boundary {
                let dense = state.dense.take();
                let len = if plan.is_some() || dense.is_some() {
                    state.cells.len()
                } else {
                    window.limit
                };
                pool.for_each(&mut state.cells[..len], page_size, |start, cells| {
                    for (i, cell) in cells.iter().enumerate() {
                        let index = start + i;
                        let mut machine = write_lock(cell);
                        if let Some(p) = &plan {
                            if p.idle.as_ref().is_some_and(|mask| mask[index]) {
                                machine.last_wait = Wait::None;
                                continue;
                            }
                            if index >= window.limit {
                                machine.last_wait = Wait::SourceShort;
                                continue;
                            }
                            machine.last_wait = Wait::None;
                            if machine.batches.is_empty() {
                                machine.start(1);
                            }
                        }
                        if let Some(rows) = &dense {
                            rows.finish(index, &mut machine);
                            if index >= window.limit {
                                continue;
                            }
                        }
                        machine.advance_window(dt, boundary, shared);
                    }
                });
            }
            state.window = None;
            if let Some(p) = plan {
                self.flows = Arc::new(p.flows);
                if let Network::Mesh(Some(ring)) = p.network {
                    state.wiring = Some(Wiring::closed(ring));
                }
            }
            if boundary {
                state.wiring = None;
            }
            self.grid.advance(&self.flows, dt);
            self.now += dt;
            stats.skipped_ms += dt.saturating_sub(window.first);
            if !boundary {
                window.left -= dt;
                window.safe -= dt;
                window.first = window.first.saturating_sub(dt);
                self.parallel.window = Some(window);
                return Ok(stats);
            }
        }
    }
}

// 只有独立网窗口会就地更新线路；不能改写旧事件的共享回执。
fn lines(flows: &mut Arc<mw_power::Allocation>) -> &mut Vec<u64> {
    &mut Arc::make_mut(flows).link_used
}
