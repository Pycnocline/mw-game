//! 逐事件对照与可选的分页推进共用同一份设备和电网状态。
mod admission;
mod collect;
mod dense;
mod exchange;
mod networks;
mod parallel;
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

type Powered = BTreeMap<usize, Vec<bool>>;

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
        if let Some(node) = self.parallel.nodes.get_mut(index) {
            *node = None;
        }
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
    fn solve(&mut self) -> Result<(Allocation, Powered), &'static str> {
        let mut loads: Vec<LoadReq> = Vec::new();
        let mut keys: Vec<(usize, bool)> = Vec::new();
        for (&id, cell) in &self.machines {
            let machine = read_lock(cell);
            for batch in machine.batches.iter() {
                loads.push(machine.load(loads.len(), batch.mode, batch.min_tier));
                keys.push((id, false));
            }
        }
        let mut client_spans = Vec::new();
        for client in &self.clients {
            let start = loads.len();
            for mut req in client.requests(self.now) {
                req.id = loads.len();
                loads.push(req);
                keys.push((usize::MAX, false));
            }
            client_spans.push(start..loads.len());
        }
        let mut starts = Vec::new();
        let mut sequence_limits = Vec::new();
        for (&id, cell) in &self.machines {
            let machine = read_lock(cell);
            if let (Ok(n), Some((mode, min_tier))) = (machine.startable(), machine.candidate()) {
                starts.push(id);
                let left = u64::MAX - machine.next_seq;
                if n > left {
                    sequence_limits.push((id, left));
                }
                for _ in 0..n {
                    loads.push(machine.load(loads.len(), mode, min_tier));
                    keys.push((id, true));
                }
            }
        }
        let alloc = self.grid.allocate(self.allocator.as_ref(), &loads);
        let mut powered: BTreeMap<usize, Vec<bool>> = self
            .machines
            .iter()
            .map(|(&id, m)| (id, vec![false; read_lock(m).batches.len()]))
            .collect();
        let mut cursor: BTreeMap<usize, usize> = BTreeMap::new();
        let mut waits: BTreeMap<usize, Wait> = BTreeMap::new();
        let mut granted_new: BTreeMap<usize, u64> = BTreeMap::new();
        for (result, &(id, is_new)) in alloc.loads.iter().zip(&keys) {
            if id == usize::MAX {
                continue;
            }
            let ok = result.granted == loads[result.id].demand;
            if is_new {
                *granted_new.entry(id).or_default() += u64::from(ok);
            } else {
                let at = cursor.entry(id).or_default();
                powered.get_mut(&id).expect("id")[*at] = ok;
                *at += 1;
            }
            let wait = waits.entry(id).or_insert(Wait::None);
            if !ok && *wait == Wait::None {
                *wait = result.wait;
            }
        }
        for (id, left) in sequence_limits {
            if granted_new.get(&id).is_some_and(|n| *n > left) {
                return Err("machine sequence exhausted");
            }
        }
        for (client, span) in self.clients.iter_mut().zip(client_spans) {
            let granted: Vec<_> = alloc.loads[span].iter().map(|r| r.granted).collect();
            client.step(self.now, &granted);
        }
        for id in starts {
            let n = granted_new.get(&id).copied().unwrap_or(0);
            write_lock(&self.machines[&id]).start(n);
            powered
                .get_mut(&id)
                .expect("id")
                .extend(std::iter::repeat_n(true, n as usize));
        }
        for (id, machine) in &self.machines {
            write_lock(machine).last_wait = waits.get(id).copied().unwrap_or(Wait::None);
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
            self.flows = alloc.clone();
            if self.now == target_ms {
                return Ok(());
            }
            let mut dt = target_ms - self.now;
            if let Some(e) = self.grid.next_event_ms(&alloc) {
                dt = dt.min(e);
            }
            let mut safe_ms = u64::MAX;
            for (id, machine) in &self.machines {
                let (next, safe) = read_lock(machine).event_limits(&powered[id]);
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
            self.grid.advance(&alloc, dt);
            for (id, machine) in &self.machines {
                write_lock(machine).advance(dt, &powered[id]);
            }
            self.now += dt;
        }
    }
}
