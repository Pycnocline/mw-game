//! Component-wise flow solving shared by every allocator strategy.

use crate::alloc::{AllocInput, Allocation, LoadResult, Wait};
use crate::route::{Method, Routes};
use crate::shared::Pools;
use crate::supplies::Supplies;
use crate::types::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Supply {
    Source(usize),
    Store(usize),
}

// The first port at a node is normally its only one. Put secondary ports
// and very sparse requests in the ordered map, preserving (node, seq) keys.
pub(crate) struct Ports {
    first: Vec<Option<(u32, Power)>>,
    other: BTreeMap<(usize, u32), Power>,
}

impl Ports {
    /// Expects nodes numbered below `slots`. Any other node still works, slower.
    pub(crate) fn new(slots: usize) -> Self {
        Self {
            first: vec![None; slots],
            other: BTreeMap::new(),
        }
    }

    /// What `port` on the node numbered `slot` can still take.
    pub(crate) fn left(&mut self, slot: usize, port: Port) -> &mut Power {
        if let Some(first) = self.first.get_mut(slot) {
            let (seq, remaining) = first.get_or_insert_with(|| (port.seq, port.capacity()));
            if *seq == port.seq {
                return remaining;
            }
        }
        self.other
            .entry((port.node, port.seq))
            .or_insert_with(|| port.capacity())
    }
}

pub(crate) fn allocate(input: &AllocInput, method: Method) -> Allocation {
    allocate_within(input, method, u64::MAX).expect("an unlimited search finishes")
}

/// 同 `allocate`，但查找步数超过 `budget` 就放弃。
pub(crate) fn allocate_within(
    input: &AllocInput,
    method: Method,
    budget: u64,
) -> Option<Allocation> {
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
    // Stable priority sort preserves source-then-store index order at ties.
    let mut order = Vec::with_capacity(sources.len() + stores.len());
    order.extend(
        (0..sources.len())
            .filter(|&i| sources[i] != 0)
            .map(Supply::Source),
    );
    order.extend(
        (0..stores.len())
            .filter(|&i| stores[i] != 0)
            .map(Supply::Store),
    );
    order.sort_by_key(|s| match *s {
        Supply::Source(i) => spec.sources[i].priority,
        Supply::Store(i) => spec.stores[i].priority,
    });
    // 多端口储能的几个口共用一份放电限额，单端口电网里这张表为空。
    let mut pools = Pools::discharge(input);
    let mut active = Supplies::new(spec.nodes, order.len());
    for (rank, supply) in order.iter().enumerate() {
        let node = match *supply {
            Supply::Source(i) => spec.sources[i].port.node,
            Supply::Store(i) => spec.stores[i].port.node,
        };
        let root = routes.root(node);
        active.append(root, rank);
        if let Supply::Store(i) = *supply {
            pools.join(i, rank, root);
        }
    }
    let loads = serve(input, |load| {
        // 超预算后剩下的申请直接跳过，结果整个丢弃。
        if routes.spent > budget {
            return Wait::SourceShort;
        }
        trial.clear();
        let mut need = load.demand;
        let root = routes.root(load.port.node);
        let mut failure = None;
        for rank in active.local(root) {
            if need == 0 {
                break;
            }
            let supply = order[rank];
            let (node, have) = match supply {
                Supply::Source(i) => (spec.sources[i].port.node, sources[i]),
                Supply::Store(i) => {
                    let drawn = trial.iter().filter_map(|&(r, moved, _)| match order[r] {
                        Supply::Store(j) => Some((j, moved)),
                        Supply::Source(_) => None,
                    });
                    (spec.stores[i].port.node, pools.cap(i, stores[i], drawn))
                }
            };
            // 同一储能的另一个口已把限额用完。
            if have == 0 {
                continue;
            }
            if have < need && active.single(root) {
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
                match order[rank] {
                    Supply::Source(i) => {
                        sources[i] -= moved;
                        source_out[i] += moved;
                        if exhausted {
                            active.exhaust(root, rank);
                        }
                    }
                    Supply::Store(i) => {
                        stores[i] -= moved;
                        store_out[i] += moved;
                        // 共用限额的口按自己的余量判断，限额见底在下面一起撤。
                        let own = pools.take(i, moved);
                        if exhausted && (!own || stores[i] == 0) {
                            active.exhaust(root, rank);
                        }
                    }
                }
            }
            pools.settle(|rank, root, empty| {
                // 限额变了，各口所在连通块缓存的短缺原因作废。
                routes.consumed(root);
                let Supply::Store(i) = order[rank] else {
                    return;
                };
                if empty && stores[i] != 0 {
                    stores[i] = 0;
                    active.exhaust(root, rank);
                }
            });
            Wait::None
        } else {
            active.wait(root, failure)
        }
    });

    // Surplus charges stores, lowest index first. Stores never feed stores.
    routes.begin_charging();
    let mut store_in = vec![0; spec.stores.len()];
    let mut rooms = Pools::charge(input);
    for (i, store) in spec.stores.iter().enumerate() {
        if topo.store_status[i] != TermStatus::Ok {
            continue;
        }
        let own = input.store_room[i].min(store.port.capacity());
        let mut want = rooms.cap(i, own, std::iter::empty());
        for rank in active.local(routes.root(store.port.node)) {
            let Supply::Source(s) = order[rank] else {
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
        rooms.take(i, store_in[i]);
        if routes.spent > budget {
            break;
        }
    }
    if routes.spent > budget {
        return None;
    }
    Some(Allocation {
        loads,
        source_out,
        store_out,
        store_in,
        link_used: routes.usage(),
    })
}

/// Port budgets span requests sharing (node, seq), even if a later request
/// has a different width. Debit only fully delivered batches.
pub(super) fn serve(input: &AllocInput, dispatch: impl FnMut(&LoadReq) -> Wait) -> Vec<LoadResult> {
    let nodes = input.spec.nodes;
    let dense = nodes <= input.loads.len().saturating_mul(4);
    serve_at(input, if dense { nodes } else { 0 }, |node| node, dispatch)
}

/// Like [`serve`], for a caller that numbers the nodes in service below `slots`.
pub(crate) fn serve_at(
    input: &AllocInput,
    slots: usize,
    slot: impl Fn(usize) -> usize,
    mut dispatch: impl FnMut(&LoadReq) -> Wait,
) -> Vec<LoadResult> {
    let mut ports = Ports::new(slots);
    let mut results = Vec::with_capacity(input.loads.len());
    for load in input.loads {
        let status = input.topo.load_status(load);
        let wait = if status != TermStatus::Ok {
            Wait::Status(status)
        } else {
            let left = ports.left(slot(load.port.node), load.port);
            if load.demand > *left {
                Wait::PortLimit
            } else if load.demand == 0 {
                Wait::None
            } else {
                let reason = dispatch(load);
                if reason == Wait::None {
                    *left -= load.demand;
                }
                reason
            }
        };
        results.push(LoadResult {
            id: load.id,
            granted: if wait == Wait::None { load.demand } else { 0 },
            wait,
        });
    }
    results
}
