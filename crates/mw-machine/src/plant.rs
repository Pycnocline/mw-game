//! 逐事件对照与可选的分页推进共用同一份设备和电网状态。
mod admission;
mod collect;
mod delta;
mod dense;
pub use delta::{ProductionCursor, ProductionDelta, ProductionMirror};
mod freight;
pub use freight::RegionalFreight;
pub use resident::DistrictStats;
mod events;
mod exchange;
mod live;
pub(crate) use live::Notice;
pub use live::OrderSelector;
mod networks;
mod parallel;
mod parallel_clients;
mod parallel_stats;
mod ports;
pub(crate) use ports::PortHandle;
mod resident;
mod reuse;
mod rewire;
mod snapshot;
mod solve;
use solve::{Powered, Request};
mod turns;
pub use snapshot::{ProductionOverview, ProductionRow};
mod window;
use parallel::Parallel;
pub use parallel_stats::ParallelStats;

use crate::machine::Machine;
use mw_power::{Allocation, Allocator, Grid, PowerClient};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard, Weak};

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
    clients: Vec<(usize, Box<dyn PowerClient>)>,
    next_client_id: usize,
    allocator: Box<dyn Allocator>,
    now: u64,
    /// What the grid is doing right now, for windows that show flows.
    flows: Arc<Allocation>,
    parallel: Parallel,
    ports: ports::Ports,
    live: live::Schedule,
    resident: Option<resident::Resident>,
    watches: live::Watches,
    previous: Option<Box<reuse::Decision>>,
    fair_turns: bool,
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
            next_client_id: 0,
            allocator,
            now: 0,
            flows: Arc::default(),
            parallel: Parallel::default(),
            ports: ports::Ports::default(),
            live: Default::default(),
            resident: None,
            watches: Default::default(),
            previous: None,
            fair_turns: false,
        }
    }

    /// Next stable machine id. A reconstructed line must preserve future command receipts.
    pub fn next_machine_id(&self) -> usize {
        self.next_id
    }

    pub fn add_machine(&mut self, machine: Machine) -> usize {
        self.close_resident();
        let id = self.next_id;
        self.next_id += 1;
        let cell = self.parallel.add(machine, self.machines.len(), id);
        self.watches.add(id);
        self.machines.insert(id, cell);
        id
    }

    /// Add an outside consumer, such as a pump. Clients are served after running
    /// batches and before new ones, in the order they were added.
    pub fn add_client(&mut self, client: Box<dyn PowerClient>) -> usize {
        self.close_resident();
        self.parallel.invalidate();
        let id = self.next_client_id;
        self.next_client_id += 1;
        self.clients.push((id, client));
        id
    }

    /// Remove a previously added consumer by the stable id returned from
    /// [`Self::add_client`], preserving the serving order of all other clients.
    pub fn remove_client(&mut self, id: usize) -> Option<Box<dyn PowerClient>> {
        let pos = self.clients.iter().position(|(cid, _)| *cid == id)?;
        self.close_resident();
        self.parallel.invalidate();
        Some(self.clients.remove(pos).1)
    }

    /// Number of registered external power clients.
    pub fn client_count(&self) -> usize {
        self.clients.len()
    }

    /// Whether an external raw machine handle has been exposed via [`Self::machine_handle`].
    pub fn is_exposed(&self) -> bool {
        self.parallel.exposed()
    }

    /// Take a machine out, for example when its block is broken.
    /// Faces made for it stop working at once: they give and take nothing.
    pub fn remove_machine(&mut self, id: usize) -> Option<Machine> {
        self.close_resident();
        let arc = self.machines.remove(&id)?;
        self.watches.remove(id);
        self.parallel.removed();
        let mut machine = match Arc::try_unwrap(arc) {
            Ok(cell) => cell.into_inner().unwrap_or_else(|e| e.into_inner()),
            Err(arc) => read_lock(&arc).clone(),
        };
        self.retire_port(id, &mut machine);
        Some(machine)
    }

    pub fn machine(&self, index: usize) -> RwLockReadGuard<'_, Machine> {
        self.flush_port(index);
        if self.parallel.cells.len() == self.next_id {
            let cell = &self.parallel.cells[index];
            self.publish_resident(index);
            self.parallel.publish(index);
            return read_lock(cell);
        }
        read_lock(&self.machines[&index])
    }

    pub fn machine_mut(&mut self, index: usize) -> RwLockWriteGuard<'_, Machine> {
        self.close_resident();
        self.parallel.invalidate();
        self.parallel.edit_site(index);
        self.flush_port_dirty(index);
        self.watches.notice(index).changed();
        write_lock(&self.machines[&index])
    }

    /// Borrow one fluid tank handle without exposing the owning machine lock.
    pub fn machine_tank(
        &self,
        index: usize,
        output: bool,
        slot: usize,
    ) -> Option<Arc<RwLock<mw_logistics::store::Tank>>> {
        let cell = self.machines.get(&index)?;
        let m = read_lock(cell);
        let tanks = if output { &m.tanks_out } else { &m.tanks_in };
        tanks.get(slot).cloned()
    }

    /// A non-owning handle for logistics faces. It stays valid until the machine
    /// is removed, then reports nothing. The plant must not be stepped while the
    /// caller holds a lock on the machine.
    pub fn machine_handle(&self, index: usize) -> Option<Weak<RwLock<Machine>>> {
        let (cell, _) = self.face_handle(index)?;
        self.watches.expose(index);
        self.note_raw_port(index);
        Some(cell)
    }

    pub(crate) fn face_handle(&self, index: usize) -> Option<(Weak<RwLock<Machine>>, Notice)> {
        let cell = self.machines.get(&index)?;
        self.publish_resident(index);
        self.parallel.publish(index);
        self.parallel.expose();
        Some((Arc::downgrade(cell), self.watches.notice(index)))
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
        self.close_resident();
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
        self.watches.notice(index).changed();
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
}
