//! Settlement layer: owns fuel and stored energy and applies an allocation over time.

use crate::alloc::{AllocInput, Allocation, Allocator};
use crate::topology::{build_topology, Topology};
use crate::types::*;

#[derive(Clone, Debug)]
pub struct Grid {
    spec: GridSpec,
    topo: Topology,
    fuel: Vec<Energy>,
    free: Vec<Power>,
    stored: Vec<Energy>,
}

impl Grid {
    pub fn new(spec: GridSpec) -> Self {
        let topo = build_topology(&spec);
        Self {
            fuel: vec![0; spec.sources.len()],
            free: vec![0; spec.sources.len()],
            stored: vec![0; spec.stores.len()],
            spec,
            topo,
        }
    }

    pub fn spec(&self) -> &GridSpec {
        &self.spec
    }

    pub fn topology(&self) -> &Topology {
        &self.topo
    }

    pub fn add_fuel(&mut self, source: usize, energy: Energy) {
        self.fuel[source] += energy;
    }

    pub fn fuel(&self, source: usize) -> Energy {
        self.fuel[source]
    }

    /// Current output of a free source such as sun or wind.
    pub fn set_free_output(&mut self, source: usize, power: Power) {
        self.free[source] = power;
    }

    pub fn stored(&self, store: usize) -> Energy {
        self.stored[store]
    }

    pub fn set_stored(&mut self, store: usize, energy: Energy) {
        self.stored[store] = energy.min(self.spec.stores[store].capacity);
    }

    pub fn allocate(&self, allocator: &dyn Allocator, loads: &[LoadReq]) -> Allocation {
        let spec = &self.spec;
        let source_avail = spec.sources.iter().enumerate().map(|(i, s)| match s.kind {
            SourceKind::Fuel => s.max_output.min(self.fuel[i]),
            SourceKind::Free => self.free[i],
        });
        allocator.allocate(&AllocInput {
            spec,
            topo: &self.topo,
            source_avail: source_avail.collect(),
            store_avail: self.stored.to_vec(),
            store_room: spec
                .stores
                .iter()
                .zip(&self.stored)
                .map(|(s, e)| s.capacity - e)
                .collect(),
            loads,
        })
    }

    /// Milliseconds until a fuel tank or store changes regime under this allocation.
    pub fn next_event_ms(&self, alloc: &Allocation) -> Option<u64> {
        let mut best: Option<u64> = None;
        let mut note = |dt: u64| best = Some(best.map_or(dt, |b| b.min(dt)).max(1));
        for (i, &out) in alloc.source_out.iter().enumerate() {
            if out > 0 && self.spec.sources[i].kind == SourceKind::Fuel {
                note(self.fuel[i] / out);
            }
        }
        for (i, store) in self.spec.stores.iter().enumerate() {
            let held = self.stored[i];
            let drain = alloc.store_out[i] + if held > 0 { store.leak } else { 0 };
            let fill = alloc.store_in[i];
            if drain > fill && held > 0 {
                note(held / (drain - fill));
            } else if fill > drain {
                note((store.capacity - held) / (fill - drain));
            }
        }
        best
    }

    /// Apply the allocation for `dt_ms`. Callers cap `dt_ms` by [`Grid::next_event_ms`].
    pub fn advance(&mut self, alloc: &Allocation, dt_ms: u64) {
        for (i, &out) in alloc.source_out.iter().enumerate() {
            if self.spec.sources[i].kind == SourceKind::Fuel {
                self.fuel[i] = self.fuel[i].saturating_sub(out * dt_ms);
            }
        }
        for (i, store) in self.spec.stores.iter().enumerate() {
            let gain = alloc.store_in[i] * dt_ms;
            let loss = (alloc.store_out[i] + store.leak) * dt_ms;
            self.stored[i] = (self.stored[i] + gain)
                .saturating_sub(loss)
                .min(store.capacity);
        }
    }
}
