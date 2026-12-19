//! 逐事件对照与可选的分页推进共用同一份设备和电网状态。
mod admission;
mod collect;
mod dense;
mod exchange;
mod networks;
mod parallel;
mod reuse;
mod rewire;
mod snapshot;
pub use snapshot::{ProductionOverview, ProductionRow};
mod window;
use parallel::Parallel;
pub use parallel::ParallelStats;

use crate::machine::Machine;
use mw_power::{Allocation, Allocator, Grid, LoadReq, PowerClient, Wait};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard, Weak};

// One temporary row per live machine in stable map order. IDs can be
// sparse after removal. No ID-indexed storage or per-batch tree lookup.
struct Powered {
    running: Vec<bool>,
    starts: Option<u64>,
    wait: Wait,
}

enum Request {
    Running(usize, usize),
    Start(usize),
    Client,
}

/// Machines plus the grid that powers them, advanced on one integer clock.
///
/// Each step settles in the shared order: running batches are served before new
/// ones, ordered by machine then batch sequence. A new batch starts only if the
/// grid grants its whole power, so no material is taken for a batch that cannot run.
pub struct Plant {
    grid: Grid,
    /// Stable ids, served in ascending order so the result never depends on layout.
    machines: BTreeMap<usize, Arc<RwLock<Machine>>>,
    next_id: usize,
    clients: Vec<Box<dyn PowerClient>>,
    allocator: Box<dyn Allocator>,
    now: u64,
    /// What the grid is doing right now, for windows that show flows.
    flows: Allocation,
    parallel: Parallel,
    previous: Option<Box<reuse::Decision>>,
}

fn read_lock<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(|e| e.into_inner())
}

fn write_lock<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(|e| e.into_inner())
}

impl Plant {
    pub fn new(grid: Grid, allocator: Box<dyn Allocator>) -> Self {
        Self {
            grid,
            machines: BTreeMap::new(),
            next_id: 0,
            clients: Vec::new(),
            allocator,
            now: 0,
            flows: Allocation::default(),
            parallel: Parallel::default(),
            previous: None,
        }
    }

    /// Next stable machine id. A reconstructed line must preserve future command receipts.
    pub fn next_machine_id(&self) -> usize {
        self.next_id
    }

    pub fn add_machine(&mut self, machine: Machine) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let cell = self.parallel.add(machine, self.machines.len(), id);
        self.machines.insert(id, cell);
        id
    }

    /// Add an outside consumer, such as a pump. Clients are served after running
    /// batches and before new ones, in the order they were added.
    pub fn add_client(&mut self, client: Box<dyn PowerClient>) -> usize {
        self.parallel.invalidate();
        self.clients.push(client);
        self.clients.len() - 1
    }

    /// Take a machine out, for example when its block is broken.
    /// Faces made for it stop working at once: they give and take nothing.
    pub fn remove_machine(&mut self, id: usize) -> Option<Machine> {
        let arc = self.machines.remove(&id)?;
        self.parallel.removed();
        Some(match Arc::try_unwrap(arc) {
            Ok(cell) => cell.into_inner().unwrap_or_else(|e| e.into_inner()),
            Err(arc) => read_lock(&arc).clone(),
        })
    }

    pub fn machine(&self, index: usize) -> RwLockReadGuard<'_, Machine> {
        if self.parallel.cells.len() == self.next_id {
            let cell = &self.parallel.cells[index];
            self.parallel.publish(index);
            return read_lock(cell);
        }
        read_lock(&self.machines[&index])
    }

    pub fn machine_mut(&mut self, index: usize) -> RwLockWriteGuard<'_, Machine> {
        self.parallel.invalidate();
        self.parallel.edit_site(index);
        write_lock(&self.machines[&index])
    }

    /// A non-owning handle for logistics faces. It stays valid until the machine
    /// is removed, then reports nothing. The plant must not be stepped while the
    /// caller holds a lock on the machine.
    pub fn machine_handle(&self, index: usize) -> Option<Weak<RwLock<Machine>>> {
        let cell = self.machines.get(&index)?;
        self.parallel.publish(index);
        self.parallel.expose();
        Some(Arc::downgrade(cell))
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Bind a new terminal without discarding an already settled production
    /// snapshot. A changed binding requires fresh grants on the next advance.
    pub fn set_machine_node(&mut self, index: usize, node: usize) {
        if self.parallel.cached_node(index) == Some(node) {
            return;
        }
        let cell = if self.parallel.cells.len() == self.next_id {
            self.parallel.nodes.resize(self.next_id, None);
            self.parallel.nodes[index] = Some(node);
            &self.parallel.cells[index]
        } else {
            &self.machines[&index]
        };
        let mut m = write_lock(cell);
        if m.port.node == node {
            return;
        }
        self.parallel.bound = None;
        self.parallel.sites = None;
        m.set_node(node);
        drop(m);
        if let Some(batch) = &mut self.parallel.admission {
            batch.loads[index].port.node = node;
        }
        self.parallel.grid_changed();
    }

    pub fn grid_mut(&mut self) -> &mut Grid {
        self.parallel.grid_changed();
        &mut self.grid
    }

    /// Power flows of the latest settlement: output of each source, charge and
    /// discharge of each store, in units per second.
    pub fn flows(&self) -> &Allocation {
        &self.flows
    }

    pub fn now_ms(&self) -> u64 {
        self.now
    }

    /// Allocate power, then start the new batches that received it.
    fn solve(&mut self) -> Result<(Allocation, Vec<Powered>), &'static str> {
        let mut loads: Vec<LoadReq> = Vec::with_capacity(self.machines.len());
        let mut keys = Vec::with_capacity(self.machines.len());
        let mut powered = Vec::with_capacity(self.machines.len());
        for (row, cell) in self.machines.values().enumerate() {
            let machine = read_lock(cell);
            powered.push(Powered {
                running: vec![false; machine.batches.len()],
                starts: None,
                wait: Wait::None,
            });
            for (index, batch) in machine.batches.iter().enumerate() {
                loads.push(machine.load(loads.len(), batch.mode, batch.min_tier));
                keys.push(Request::Running(row, index));
            }
        }
        let mut client_spans = Vec::new();
        for client in &self.clients {
            let start = loads.len();
            for mut req in client.requests(self.now) {
                req.id = loads.len();
                loads.push(req);
                keys.push(Request::Client);
            }
            client_spans.push(start..loads.len());
        }
        let mut sequence_limits = Vec::new();
        for (row, cell) in self.machines.values().enumerate() {
            let machine = read_lock(cell);
            if let (Ok(n), Some((mode, min_tier))) = (machine.startable(), machine.candidate()) {
                powered[row].starts = Some(0);
                let left = u64::MAX - machine.next_seq;
                if n > left {
                    sequence_limits.push((row, left));
                }
                for _ in 0..n {
                    loads.push(machine.load(loads.len(), mode, min_tier));
                    keys.push(Request::Start(row));
                }
            }
        }
        let alloc = self.dispatch(&loads);
        for (result, key) in alloc.loads.iter().zip(keys) {
            let row = match key {
                Request::Client => continue,
                Request::Running(row, _) | Request::Start(row) => row,
            };
            let state = &mut powered[row];
            let ok = result.granted == loads[result.id].demand;
            if let Request::Running(_, index) = key {
                state.running[index] = ok;
            } else {
                *state.starts.as_mut().expect("start request") += u64::from(ok);
            }
            if !ok && state.wait == Wait::None {
                state.wait = result.wait;
            }
        }
        for (row, left) in sequence_limits {
            if powered[row].starts.is_some_and(|n| n > left) {
                return Err("machine sequence exhausted");
            }
        }
        for (client, span) in self.clients.iter_mut().zip(client_spans) {
            let granted: Vec<_> = alloc.loads[span].iter().map(|r| r.granted).collect();
            client.step(self.now, &granted);
        }
        for (cell, state) in self.machines.values().zip(&mut powered) {
            let mut machine = write_lock(cell);
            if let Some(n) = state.starts {
                machine.start(n);
                state.running.extend(std::iter::repeat_n(true, n as usize));
            }
            machine.last_wait = state.wait;
        }
        Ok((alloc, powered))
    }

    /// Run to `target_ms`. Same inputs give the same state however the span is cut.
    pub fn advance_to(&mut self, target_ms: u64) -> Result<(), &'static str> {
        if target_ms < self.now {
            return Err("cannot move game time backwards");
        }
        self.parallel.invalidate();
        loop {
            let (alloc, powered) = self.solve()?;
            self.flows = alloc;
            if self.now == target_ms {
                return Ok(());
            }
            let mut dt = target_ms - self.now;
            if let Some(e) = self.grid.next_event_ms(&self.flows) {
                dt = dt.min(e);
            }
            let mut safe_ms = u64::MAX;
            for (machine, state) in self.machines.values().zip(&powered) {
                let (next, safe) = read_lock(machine).event_limits(&state.running);
                dt = dt.min(next);
                safe_ms = safe_ms.min(safe);
            }
            for client in &self.clients {
                if let Some(e) = client.next_event_ms(self.now) {
                    dt = dt.min(e.saturating_sub(self.now).max(1));
                }
            }
            if dt > safe_ms {
                return Err("machine energy counter exhausted");
            }
            self.grid.advance(&self.flows, dt);
            for (machine, state) in self.machines.values().zip(&powered) {
                write_lock(machine).advance(dt, &state.running);
            }
            self.now += dt;
        }
    }
}
