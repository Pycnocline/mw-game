//! Component-wise flow solving shared by every allocator strategy.

use crate::alloc::{AllocInput, Allocation, LoadResult, Wait};
use crate::route::{Method, Routes};
use crate::supplies::Supplies;
use crate::types::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Supply {
    Source(usize),
    Store(usize),
}

pub(crate) fn allocate(input: &AllocInput, method: Method) -> Allocation {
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
    let mut active = Supplies::new(order.iter().enumerate().filter_map(
        |(rank, &(_, _, supply))| {
            let (node, have) = match supply {
                Supply::Source(i) => (spec.sources[i].port.node, sources[i]),
                Supply::Store(i) => (spec.stores[i].port.node, stores[i]),
            };
            (have != 0).then(|| (routes.root(node), rank))
        },
    ));
    let mut loads = Vec::with_capacity(input.loads.len());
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
            let root = routes.root(load.port.node);
            let group = active.local(root);
            let mut failure = None;
            for &rank in group.into_iter().flatten() {
                if need == 0 {
                    break;
                }
                let supply = order[rank].2;
                let (node, have) = match supply {
                    Supply::Source(i) => (spec.sources[i].port.node, sources[i]),
                    Supply::Store(i) => (spec.stores[i].port.node, stores[i]),
                };
                if have < need && group.is_some_and(|g| g.len() == 1) {
                    if let Some(reason) = routes.shortfall(load.port.node, node, have) {
                        if reason != Wait::SourceShort {
                            failure = Some((rank, reason));
                        }
                        break;
                    }
                }
                let (moved, blocked) = routes.push(load.port.node, node, have.min(need));
                if moved > 0 {
                    trial.push((rank, moved, moved == have));
                }
                need -= moved;
                if moved == 0 || blocked.is_some() {
                    failure = Some((rank, blocked.map_or(Wait::NoPath, Wait::Link)));
                }
            }
            routes.finish_batch(need == 0);
            if need == 0 {
                routes.consumed(root);
                for &(rank, moved, exhausted) in &trial {
                    if exhausted {
                        active.exhaust(root, rank);
                    }
                    match order[rank].2 {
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
                result.wait = active.wait(root, failure);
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
        let group = active.local(routes.root(store.port.node));
        for &rank in group.into_iter().flatten() {
            let Supply::Source(s) = order[rank].2 else {
                continue;
            };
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
