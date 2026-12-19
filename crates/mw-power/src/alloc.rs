//! Allocation layer: pure data in, pure data out. Swap [`Allocator`] to change the
//! algorithm; settlement and callers do not care how the answer was found.

use crate::route::{Method, Routes};
use crate::topology::Topology;
use crate::types::*;
use std::collections::BTreeMap;

/// Why a load received nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    None,
    Status(TermStatus),
    /// The load's own port is smaller than its demand.
    PortLimit,
    /// Sources cannot deliver a whole batch.
    SourceShort,
    /// This link (cable or transformer, by index) is the saturated bottleneck.
    Link(usize),
    NoPath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadResult {
    pub id: usize,
    pub granted: Power,
    pub wait: Wait,
}

pub struct AllocInput<'a> {
    pub spec: &'a GridSpec,
    pub topo: &'a Topology,
    /// Output each source could give now, before its own caps.
    pub source_avail: Vec<Power>,
    /// Discharge each store could give now.
    pub store_avail: Vec<Power>,
    /// Energy room, expressed as the power that fills it in one millisecond.
    pub store_room: Vec<Power>,
    /// In priority order: earlier loads are served first.
    pub loads: &'a [LoadReq],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allocation {
    pub loads: Vec<LoadResult>,
    pub source_out: Vec<Power>,
    pub store_out: Vec<Power>,
    pub store_in: Vec<Power>,
    pub link_used: Vec<Power>,
}

pub trait Allocator: Send + Sync {
    fn allocate(&self, input: &AllocInput) -> Allocation;

    /// Opt in only if all decisions are local to the supplied network and
    /// concurrent calls on independent networks cannot affect each other.
    fn supports_independent_networks(&self) -> bool {
        false
    }

    /// Allow priority-preserving star and radial allocations and reuse across
    /// unchanged intervals. Only opt in if both are equivalent to this strategy
    /// and calls to `allocate` have no side effects.
    fn supports_flow_windows(&self) -> bool {
        false
    }

    /// Also allow grouping multiple sources by stable priority on a path
    /// or cycle. Only valid for the same signed residual flow semantics.
    fn supports_multi_source_windows(&self) -> bool {
        false
    }

    /// Opt in to summing unsigned shortest-path reservations when no
    /// request on a simple cable ring or path needs a detour.
    fn supports_greedy_line(&self) -> bool {
        false
    }

    /// Allow exact single-source shortest-path aggregation and reuse of the
    /// same grants when cutting or restoring a proven redundant cable.
    /// Star and radial equivalence alone does not imply mesh equivalence.
    fn supports_mesh_windows(&self) -> bool {
        false
    }
}

/// Loads in order, each by shortest path, whole batch or nothing.
pub struct GreedyAllocator;

/// Maximize grants in load priority order, taking whole batches only.
///
/// A supply is exhausted or has no residual path before the next one is
/// tried. Once cut off, it stays cut off for this load: augmenting paths
/// from other supplies cannot enter the set unable to reach that load.
/// Thus a failed batch has no feasible routing with earlier grants fixed.
/// Lower priority batches never displace a higher priority grant.
pub struct FlowAllocator;

#[derive(Clone, Copy)]
enum Supply {
    Source(usize),
    Store(usize),
}

impl Allocator for GreedyAllocator {
    fn supports_greedy_line(&self) -> bool {
        true
    }

    fn allocate(&self, input: &AllocInput) -> Allocation {
        allocate(input, Method::Greedy)
    }
}

impl Allocator for FlowAllocator {
    fn supports_independent_networks(&self) -> bool {
        true
    }

    fn allocate(&self, input: &AllocInput) -> Allocation {
        allocate(input, Method::Flow)
    }

    fn supports_flow_windows(&self) -> bool {
        true
    }

    fn supports_multi_source_windows(&self) -> bool {
        true
    }

    fn supports_mesh_windows(&self) -> bool {
        true
    }
}

fn allocate(input: &AllocInput, method: Method) -> Allocation {
    let (spec, topo) = (input.spec, input.topo);
    let mut routes = Routes::new(spec, topo, method);
    let capped = |avail: Power, max: Power, port: &Port, ok: bool| {
        if ok {
            avail.min(max).min(port.capacity())
        } else {
            0
        }
    };
    let mut sources: Vec<Power> = spec
        .sources
        .iter()
        .enumerate()
        .map(|(i, s)| {
            capped(
                input.source_avail[i],
                s.max_output,
                &s.port,
                topo.source_status[i] == TermStatus::Ok,
            )
        })
        .collect();
    let mut stores: Vec<Power> = spec
        .stores
        .iter()
        .enumerate()
        .map(|(i, s)| {
            capped(
                input.store_avail[i],
                Power::MAX,
                &s.port,
                topo.store_status[i] == TermStatus::Ok,
            )
        })
        .collect();
    let mut source_out = vec![0; sources.len()];
    let mut store_out = vec![0; stores.len()];
    let mut trial = Vec::new();
    let mut order: Vec<(u8, usize, Supply)> = Vec::new();
    order.extend(
        spec.sources
            .iter()
            .enumerate()
            .map(|(i, s)| (s.priority, i, Supply::Source(i))),
    );
    order.extend(
        spec.stores
            .iter()
            .enumerate()
            .map(|(i, s)| (s.priority, i + spec.sources.len(), Supply::Store(i))),
    );
    order.sort_by_key(|o| (o.0, o.1));

    // Loads sharing a port, keyed by (node, seq), share its capacity.
    let mut port_left: BTreeMap<(usize, u32), Power> = BTreeMap::new();
    let mut loads = Vec::new();
    for load in input.loads {
        let status = topo.load_status(load);
        let mut result = LoadResult {
            id: load.id,
            granted: 0,
            wait: Wait::None,
        };
        if status != TermStatus::Ok {
            result.wait = Wait::Status(status);
        } else if load.demand
            > *port_left
                .entry((load.port.node, load.port.seq))
                .or_insert(load.port.capacity())
        {
            result.wait = Wait::PortLimit;
        } else if load.demand > 0 {
            trial.clear();
            let mut need = load.demand;
            let mut wait = Wait::SourceShort;
            for &(_, _, supply) in &order {
                if need == 0 {
                    break;
                }
                let (node, have) = match supply {
                    Supply::Source(i) => (spec.sources[i].port.node, sources[i]),
                    Supply::Store(i) => (spec.stores[i].port.node, stores[i]),
                };
                if have == 0 {
                    continue;
                }
                let (moved, blocked) = routes.push(load.port.node, node, have.min(need));
                if moved > 0 {
                    trial.push((supply, moved));
                }
                need -= moved;
                if moved == 0 || blocked.is_some() {
                    wait = blocked.map_or(Wait::NoPath, Wait::Link);
                }
            }
            routes.finish_batch(need == 0);
            if need == 0 {
                for &(supply, moved) in &trial {
                    match supply {
                        Supply::Source(i) => {
                            sources[i] -= moved;
                            source_out[i] += moved;
                        }
                        Supply::Store(i) => {
                            stores[i] -= moved;
                            store_out[i] += moved;
                        }
                    }
                }
                result.granted = load.demand;
                *port_left
                    .entry((load.port.node, load.port.seq))
                    .or_default() -= load.demand;
            } else {
                result.wait = wait;
            }
        }
        loads.push(result);
    }

    // Surplus charges stores, lowest index first. Stores never feed stores.
    routes.begin_charging();
    let mut store_in = vec![0; spec.stores.len()];
    for (i, store) in spec.stores.iter().enumerate() {
        if topo.store_status[i] != TermStatus::Ok {
            continue;
        }
        let mut want = input.store_room[i].min(store.port.capacity());
        for &(_, _, supply) in &order {
            let Supply::Source(s) = supply else { continue };
            let allowed =
                spec.sources[s].kind == SourceKind::Free || store.charge == ChargeMode::Any;
            if want == 0 || sources[s] == 0 || !allowed {
                continue;
            }
            let cap = sources[s].min(want);
            let (moved, _) = routes.push(store.port.node, spec.sources[s].port.node, cap);
            routes.finish_batch(true);
            sources[s] -= moved;
            source_out[s] += moved;
            want -= moved;
            store_in[i] += moved;
        }
    }
    Allocation {
        loads,
        source_out,
        store_out,
        store_in,
        link_used: routes.usage(),
    }
}
