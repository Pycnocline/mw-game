//! 多源环和断环后的长链。沿环编号后，每次从负载到电源的最短路
//! 只需修改区间两端，最后用一次前缀和还原全部线路的有向流量。

use super::Ring;
use crate::route::Method;
use crate::{Allocation, Grid, LinkKind, LoadReq, LoadResult, Power, TermStatus, Wait, MAX_TIER};

struct Line {
    // 按遍历顺序，edges[i] 从位置 i 通往下一位置，rank 是节点的反查表。
    edges: Vec<usize>,
    rank: Vec<usize>,
    closed: bool,
}

const NONE: usize = usize::MAX;

impl Line {
    fn trace(grid: &Grid) -> Option<Self> {
        let spec = grid.spec();
        let n = spec.nodes;
        let m = spec.links.len();
        // 拆下整块电缆时可以留下一个无端口的孤立编号。
        if m == 0 || !(m..=m + 2).contains(&n) {
            return None;
        }
        let mut adjacent = vec![[NONE; 2]; n];
        for (id, edge) in spec.links.iter().enumerate() {
            if edge.a == edge.b
                || !matches!(edge.kind, LinkKind::Cable { rated_tier } if rated_tier <= MAX_TIER)
                || !grid.topology().link_usable(edge)
            {
                return None;
            }
            for node in [edge.a, edge.b] {
                let slots = &mut adjacent[node];
                if slots[1] != NONE {
                    return None;
                }
                slots[usize::from(slots[0] != NONE)] = id;
            }
        }
        let closed = n == m;
        let first = if closed {
            0
        } else {
            adjacent.iter().position(|&[a, b]| a != NONE && b == NONE)?
        };
        let mut rank = vec![NONE; n];
        let mut edges = Vec::with_capacity(m);
        let (mut at, mut previous) = (first, NONE);
        loop {
            if rank[at] != NONE {
                return None;
            }
            rank[at] = edges.len();
            let [a, b] = adjacent[at];
            let id = if a == previous { b } else { a };
            if id == NONE {
                break;
            }
            edges.push(id);
            previous = id;
            let e = spec.links[id];
            at = if e.a == at { e.b } else { e.a };
            if at == first {
                break;
            }
        }
        if edges.len() != m || closed != (at == first) {
            return None;
        }
        Some(Self {
            edges,
            rank,
            closed,
        })
    }

    fn forward(&self, from: usize, to: usize) -> bool {
        if !self.closed {
            return from < to;
        }
        let len = self.edges.len();
        let distance = (to + len - from) % len;
        // 同长时以负载一侧最先出现的边为准，与逐请求搜索一致。
        distance < len - distance
            || (distance == len - distance && self.edges[from] < self.edges[(from + len - 1) % len])
    }

    fn position(&self, node: usize) -> Option<usize> {
        self.rank.get(node).copied().filter(|&r| r != NONE)
    }
}

struct Traffic {
    // 分方向累计。仅检查相抵后的净流量会漏掉较早请求的局部过载。
    delta: Vec<[i64; 2]>,
    wrap: [i64; 2],
}

impl Traffic {
    fn add(&mut self, line: &Line, from: usize, to: usize, amount: Power) {
        if from == to {
            return;
        }
        let (start, end, dir) = if line.forward(from, to) {
            (from, to, 0)
        } else {
            (to, from, 1)
        };
        let amount = amount as i64;
        self.delta[start][dir] += amount;
        self.delta[end][dir] -= amount;
        if start > end {
            self.wrap[dir] += amount;
        }
    }

    fn finish(
        self,
        grid: &Grid,
        line: Line,
        alloc: Allocation,
        method: Method,
    ) -> Option<(Allocation, Option<Ring>)> {
        let links = &grid.spec().links;
        let mut signed = (method == Method::Flow).then(|| vec![0; links.len()]);
        let mut gross = vec![0; links.len()];
        let [mut forward, mut back] = self.wrap;
        for (edge, [plus, minus]) in line.edges.into_iter().zip(self.delta) {
            forward += plus;
            back += minus;
            if let Some(net) = &mut signed {
                net[edge] = forward - back;
            }
            // 任一授予前缀在该边上的用量均不超过双向之和。若它合规，
            // 每一笔首选路径在轮到它时都放得下，无须改道或回滚。
            gross[edge] = (forward + back) as Power;
            if gross[edge] > links[edge].capacity {
                return None;
            }
        }
        let Some(signed) = signed else {
            // 固定路径策略不能用反向传输抵消之前的预留。
            return Some((
                Allocation {
                    link_used: gross,
                    ..alloc
                },
                None,
            ));
        };
        let link_used = signed.iter().map(|v| v.unsigned_abs()).collect();
        let ring = line.closed.then(|| Ring::multi(signed, gross, links));
        Some((Allocation { link_used, ..alloc }, ring))
    }
}

fn valid_ports(grid: &Grid, loads: &[LoadReq], line: &Line, q: Power) -> bool {
    let mut seq = vec![None; line.rank.len()];
    let mut ordered = true;
    for (id, req) in loads.iter().enumerate() {
        let p = req.port;
        if req.id != id
            || req.demand != q
            || p.tier > MAX_TIER
            || p.capacity() < q
            || line.position(p.node).is_none()
            || grid.topology().load_status(req) != TermStatus::Ok
        {
            return false;
        }
        ordered &= seq[p.node].replace(p.seq).is_none_or(|last| last < p.seq);
    }
    if ordered {
        return true;
    }
    // 只有负载之间才会共享同一端口额度。乱序时只查重，不按散列顺序分配。
    let mut keys = std::collections::HashSet::with_capacity(loads.len());
    loads.iter().all(|r| keys.insert((r.port.node, r.port.seq)))
}

pub(super) fn greedy(grid: &Grid, loads: &[LoadReq]) -> Option<Allocation> {
    route(grid, loads, Method::Greedy).map(|(allocation, _)| allocation)
}

pub(super) fn solve(grid: &Grid, loads: &[LoadReq]) -> Option<(Allocation, Option<Ring>)> {
    route(grid, loads, Method::Flow)
}

fn route(grid: &Grid, loads: &[LoadReq], method: Method) -> Option<(Allocation, Option<Ring>)> {
    let spec = grid.spec();
    if spec.sources.is_empty() || !spec.stores.is_empty() {
        return None;
    }
    let q = loads.first().map_or(1, |r| r.demand);
    let total = q.checked_mul(loads.len() as Power)?;
    // 双向差分、前缀和与每笔流量的绝对值均不超过请求总量。
    if q == 0 || total > i64::MAX as Power {
        return None;
    }
    let line = Line::trace(grid)?;
    if !valid_ports(grid, loads, &line, q) {
        return None;
    }
    let mut traffic = Traffic {
        delta: vec![[0; 2]; spec.links.len() + 1],
        wrap: [0; 2],
    };
    let mut order: Vec<_> = (0..spec.sources.len()).collect();
    order.sort_unstable_by_key(|&i| (spec.sources[i].priority, i));
    let mut source_out = vec![0; order.len()];
    let mut supplied = 0;
    for i in order {
        let source = &spec.sources[i];
        // retire_source 保留序号，原分配器对该位置始终给出零出力。
        // 其他悬空端口可能正在重新接线，仍交给原分配器。
        if source.port.node == usize::MAX
            && grid.topology().source_status[i] == TermStatus::NoSupply
        {
            continue;
        }
        let to = line.position(source.port.node)?;
        if source.port.tier > MAX_TIER
            || source.port.width == 0
            || grid.topology().source_status[i] != TermStatus::Ok
        {
            return None;
        }
        let available = grid
            .source_available(i)
            .min(source.max_output)
            .min(source.port.capacity());
        source_out[i] = available.min(total - supplied);
        let end = supplied + source_out[i];
        // 一批可跨电源，循环每次必定耗尽一个电源或满足一个负载。
        while supplied < end {
            let req = &loads[(supplied / q) as usize];
            let amount = (q - supplied % q).min(end - supplied);
            traffic.add(&line, line.rank[req.port.node], to, amount);
            supplied += amount;
        }
    }
    // 余量不足整批时由原分配器决定回滚、等待原因和后续可授予请求。
    if supplied % q != 0 {
        return None;
    }
    let granted = (supplied / q) as usize;
    let loads = (0..loads.len())
        .map(|id| LoadResult {
            id,
            granted: if id < granted { q } else { 0 },
            wait: if id < granted {
                Wait::None
            } else {
                Wait::SourceShort
            },
        })
        .collect();
    traffic.finish(
        grid,
        line,
        Allocation {
            source_out,
            loads,
            ..Default::default()
        },
        method,
    )
}

#[cfg(test)]
mod tests;
