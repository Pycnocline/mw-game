//! A single signed variable per usable cable. An augmentation may cancel
//! another path, but cannot revoke a terminal's accepted batch.
use mw_power::{AllocInput, GridSpec, LinkKind, LoadResult, Power, TermStatus, Wait};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
pub(crate) struct Arc {
    pub to: usize,
    pub edge: usize,
    pub sign: i128,
}

pub(crate) struct Supply {
    pub node: usize,
    pub priority: u8,
    pub index: usize,
    pub cap: Power,
    /// 多端口储能各口共用的 `(主条目下标, 整台限额)`。
    pub pool: Option<(usize, Power)>,
}

pub(crate) struct Network {
    pub adj: Vec<Vec<Arc>>,
    pub capacities: Vec<i128>,
    one_way: Vec<bool>,
    pub supplies: Vec<Supply>,
}

impl Network {
    pub fn new(i: &AllocInput) -> Self {
        let (s, t) = (i.spec, i.topo);
        let mut adj = vec![vec![]; s.nodes];
        let mut capacities = vec![0; s.links.len()];
        for (edge, l) in s.links.iter().enumerate() {
            if t.link_usable(l) && l.a != l.b {
                capacities[edge] = l.capacity.into();
                adj[l.a].push(Arc {
                    to: l.b,
                    edge,
                    sign: 1,
                });
                adj[l.b].push(Arc {
                    to: l.a,
                    edge,
                    sign: -1,
                });
            }
        }
        let mut supplies = Vec::new();
        for (index, v) in s.sources.iter().enumerate() {
            if t.source_status[index] == TermStatus::Ok {
                supplies.push(Supply {
                    index,
                    node: v.port.node,
                    priority: v.priority,
                    cap: i.source_avail[index]
                        .min(v.max_output)
                        .min(v.port.capacity()),
                    pool: None,
                });
            }
        }
        for (j, v) in s.stores.iter().enumerate() {
            if t.store_status[j] == TermStatus::Ok {
                supplies.push(Supply {
                    index: s.sources.len() + j,
                    node: v.port.node,
                    priority: v.priority,
                    cap: i.store_avail[j].min(v.port.capacity()),
                    pool: slot(s, j)
                        .map(|k| (k, i.store_avail[k].min(s.stores[k].port.capacity()))),
                });
            }
        }
        supplies.sort_unstable_by_key(|s| (s.priority, s.index));
        Self {
            adj,
            capacities,
            one_way: s.links.iter().map(|l| l.kind == LinkKind::Diode).collect(),
            supplies,
        }
    }
}

/// 有附加端口的储能返回主条目下标。
pub(crate) fn slot(spec: &GridSpec, j: usize) -> Option<usize> {
    let slot = spec.stores[j].shared.unwrap_or(j);
    let shared = slot != j || spec.stores.iter().any(|v| v.shared == Some(j));
    shared.then_some(slot)
}

impl Network {
    /// 沿 `sign` 方向（`a` 到 `b` 为正）最多能走多少；二极管反向只能撤回已有流量。
    pub fn limit(&self, edge: usize, sign: i128) -> i128 {
        if sign < 0 && self.one_way[edge] {
            0
        } else {
            self.capacities[edge]
        }
    }

    /// 第 `k` 个供给还能给出的量，多端口储能另受整台限额约束。
    pub fn spare(&self, out: &[Power], k: usize) -> Power {
        let s = &self.supplies[k];
        let own = s.cap - out[k];
        let Some((slot, limit)) = s.pool else {
            return own;
        };
        let used: Power = (self.supplies.iter().zip(out))
            .filter(|(v, _)| v.pool.is_some_and(|p| p.0 == slot))
            .map(|(_, &n)| n)
            .sum();
        own.min(limit - used)
    }
}

#[derive(Clone)]
pub(crate) struct State {
    pub flow: Vec<i128>,
    pub out: Vec<Power>,
    pub left: BTreeMap<(usize, u32), Power>,
    pub loads: Vec<LoadResult>,
}

impl State {
    pub fn new(i: &AllocInput, net: &Network) -> Self {
        let mut left = BTreeMap::new();
        for l in i.loads {
            if i.topo.load_status(l) == TermStatus::Ok {
                left.entry((l.port.node, l.port.seq))
                    .or_insert(l.port.capacity());
            }
        }
        Self {
            flow: vec![0; net.capacities.len()],
            out: vec![0; net.supplies.len()],
            left,
            loads: i
                .loads
                .iter()
                .map(|l| LoadResult {
                    id: l.id,
                    granted: 0,
                    wait: Wait::None,
                })
                .collect(),
        }
    }

    /// Failed attempts belong to a disposable branch.
    pub fn reserve(&mut self, i: &AllocInput, net: &Network, j: usize) -> Result<(), Wait> {
        let load = &i.loads[j];
        let status = i.topo.load_status(load);
        if status != TermStatus::Ok {
            return Err(Wait::Status(status));
        }
        let key = (load.port.node, load.port.seq);
        if self.left[&key] < load.demand {
            return Err(Wait::PortLimit);
        }
        let mut need = load.demand;
        for (k, s) in net.supplies.iter().enumerate() {
            if need == 0 {
                break;
            }
            let sent = push(
                net,
                &mut self.flow,
                s.node,
                load.port.node,
                need.min(net.spare(&self.out, k)),
                false,
            );
            self.out[k] += sent;
            need -= sent;
        }
        if need > 0 {
            return Err(self.cut(net, load.port.node));
        }
        *self.left.get_mut(&key).unwrap() -= load.demand;
        self.loads[j].granted = load.demand;
        Ok(())
    }

    fn cut(&self, net: &Network, load: usize) -> Wait {
        // Reachable from any non-exhausted supply (source side of a minimum cut).
        let mut seen = vec![false; net.adj.len()];
        let mut queue = Vec::new();
        for (k, s) in net.supplies.iter().enumerate() {
            if net.spare(&self.out, k) > 0 && !seen[s.node] {
                queue.push(s.node);
                seen[s.node] = true;
            }
        }
        let mut head = 0;
        while head < queue.len() {
            let u = queue[head];
            head += 1;
            for a in &net.adj[u] {
                if !seen[a.to] && self.flow[a.edge] * a.sign < net.limit(a.edge, a.sign) {
                    seen[a.to] = true;
                    queue.push(a.to);
                }
            }
        }
        let mut visit = vec![false; net.adj.len()];
        queue.clear();
        queue.push(load);
        visit[load] = true;
        let mut link = None;
        while let Some(u) = queue.pop() {
            for a in &net.adj[u] {
                if seen[a.to] {
                    link = Some(link.map_or(a.edge, |j: usize| j.min(a.edge)));
                } else if !visit[a.to] {
                    visit[a.to] = true;
                    queue.push(a.to);
                }
            }
        }
        if let Some(edge) = link {
            Wait::Link(edge)
        } else if net.supplies.iter().any(|s| visit[s.node]) {
            Wait::SourceShort
        } else {
            Wait::NoPath
        }
    }
}

// Search from the receiving node to reproduce the public allocator's stable
// path order. During charging, flow stores absolute reservations instead.
pub(crate) fn push(
    net: &Network,
    flow: &mut [i128],
    from: usize,
    to: usize,
    cap: Power,
    charge: bool,
) -> Power {
    if from == to || cap == 0 {
        return cap;
    }
    let mut parent = vec![None; net.adj.len()];
    let mut queue = Vec::new();
    let mut moved = 0;
    while moved < cap {
        parent.fill(None);
        queue.clear();
        parent[to] = Some(Arc::default());
        queue.push(to);
        let mut head = 0;
        let room = |a: &Arc| {
            net.limit(a.edge, a.sign)
                - if charge {
                    flow[a.edge]
                } else {
                    flow[a.edge] * a.sign
                }
        };
        while head < queue.len() && parent[from].is_none() {
            let u = queue[head];
            head += 1;
            for a in &net.adj[u] {
                let rev = Arc {
                    to: u,
                    edge: a.edge,
                    sign: -a.sign,
                };
                if parent[a.to].is_none() && room(&rev) > 0 {
                    parent[a.to] = Some(rev);
                    queue.push(a.to);
                }
            }
        }
        if parent[from].is_none() {
            break;
        }
        let mut step = i128::from(cap - moved);
        let mut at = from;
        while at != to {
            let a = parent[at].unwrap();
            step = step.min(room(&a));
            at = a.to;
        }
        at = from;
        while at != to {
            let a = parent[at].unwrap();
            flow[a.edge] += if charge { step } else { a.sign * step };
            at = a.to;
        }
        moved += step as Power;
    }
    moved
}
