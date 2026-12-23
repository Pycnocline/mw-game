//! 给 `check_allocation` 用的独立判定：这批负载能不能同时整批供上。
//! 只做最朴素的最大流，不复用任何分配器的代码。
use crate::flow::slot;
use mw_power::{AllocInput, LinkKind, LoadReq, TermStatus};

/// `(起点, 终点, 余量)`；下标异或 1 就是反向边。
struct Residual(Vec<(usize, usize, u64)>);

impl Residual {
    fn add(&mut self, from: usize, to: usize, forward: u64, back: u64) {
        self.0.push((from, to, forward));
        self.0.push((to, from, back));
    }

    /// 反复找最短增广路（Edmonds-Karp），返回总流量。
    fn max_flow(&mut self, start: usize, end: usize, vertices: usize) -> u64 {
        let mut total = 0;
        loop {
            let mut via = vec![None; vertices];
            let mut queue = vec![start];
            let mut head = 0;
            while head < queue.len() && via[end].is_none() {
                for (e, &(from, to, room)) in self.0.iter().enumerate() {
                    if from == queue[head] && room > 0 && to != start && via[to].is_none() {
                        via[to] = Some(e);
                        queue.push(to);
                    }
                }
                head += 1;
            }
            let mut path = Vec::new();
            let mut v = end;
            while let Some(e) = via[v] {
                path.push(e);
                v = self.0[e].0;
            }
            let Some(push) = path.iter().map(|&e| self.0[e].2).min() else {
                return total;
            };
            for e in path {
                self.0[e].2 -= push;
                self.0[e ^ 1].2 += push;
            }
            total += push;
        }
    }
}

/// 不给储能充电时，`loads` 能否全部足额供上。端口限额由调用方先查过。
pub(crate) fn feasible(i: &AllocInput, loads: &[LoadReq]) -> bool {
    let (s, t) = (i.spec, i.topo);
    let (start, end) = (s.nodes, s.nodes + 1);
    let mut g = Residual(Vec::new());
    for l in s.links.iter().filter(|l| t.link_usable(l)) {
        let back = if l.kind == LinkKind::Diode {
            0
        } else {
            l.capacity
        };
        g.add(l.a, l.b, l.capacity, back);
    }
    for (j, v) in s.sources.iter().enumerate() {
        if t.source_status[j] == TermStatus::Ok {
            let cap = v.max_output.min(i.source_avail[j]).min(v.port.capacity());
            g.add(start, v.port.node, cap, 0);
        }
    }
    // 每台储能占一个中间点；多端口储能先过整台限额，再分到各端口。
    let mut pooled = vec![false; s.stores.len()];
    for (j, v) in s.stores.iter().enumerate() {
        if t.store_status[j] != TermStatus::Ok {
            continue;
        }
        let shared = slot(s, j);
        let k = shared.unwrap_or(j);
        let pool = s.nodes + 2 + k;
        if !std::mem::replace(&mut pooled[k], true) {
            let limit = match shared {
                Some(_) => i.store_avail[k].min(s.stores[k].port.capacity()),
                None => u64::MAX,
            };
            g.add(start, pool, limit, 0);
        }
        g.add(
            pool,
            v.port.node,
            i.store_avail[j].min(v.port.capacity()),
            0,
        );
    }
    let mut want = 0;
    for l in loads {
        g.add(l.port.node, end, l.demand, 0);
        want += l.demand;
    }
    g.max_flow(start, end, s.nodes + 2 + s.stores.len()) == want
}
