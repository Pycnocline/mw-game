//! 单电源、无拥塞的同级电缆网。把各负载的稳定最短路径并成一棵树，
//! 只按深度逆序累计一次。任一前提不成立就交给常规分配器。

use crate::{Allocation, Grid, LinkKind, LoadReq, LoadResult, Power, TermStatus, Wait, MAX_TIER};

type Parents = Vec<(usize, usize)>;

pub(super) fn solve(grid: &Grid, loads: &[LoadReq]) -> Option<(Allocation, Parents)> {
    let spec = grid.spec();
    let [source] = spec.sources.as_slice() else {
        return None;
    };
    if !spec.stores.is_empty()
        || source.port.tier > MAX_TIER
        || source.port.width == 0
        || grid.topology().source_status[0] != TermStatus::Ok
    {
        return None;
    }

    let q = loads.first().map_or(1, |l| l.demand);
    if q == 0 {
        return None;
    }
    let supply = grid
        .source_available(0)
        .min(source.max_output)
        .min(source.port.capacity());
    let granted = loads.len().min(usize::try_from(supply / q).ok()?);
    // 供电端正好耗尽后，剩余请求才一定全部等待电源。
    // 不足整批的余量仍可能受线路限制，影响等待原因。
    if granted < loads.len() && supply % q != 0 {
        return None;
    }
    let root = source.port.node;
    let mut demand = collect(grid, loads, q, granted)?;
    let (order, parents) = paths(grid, root)?;
    let mut link_used = vec![0; spec.links.len()];
    // 每个子树只向根送一次需求。若最终流量合规，任一获电请求
    // 在轮到它时，其整条首选路径必然仍有足够余量，无须改道。
    for &node in order[1..].iter().rev() {
        let (parent, edge) = parents[node];
        if demand[node] > spec.links[edge].capacity {
            return None;
        }
        link_used[edge] = demand[node];
        demand[parent] = demand[parent].checked_add(demand[node])?;
    }
    let allocation = Allocation {
        source_out: vec![demand[root]],
        loads: (0..loads.len())
            .map(|id| LoadResult {
                id,
                granted: if id < granted { q } else { 0 },
                wait: if id < granted {
                    Wait::None
                } else {
                    Wait::SourceShort
                },
            })
            .collect(),
        link_used,
        ..Default::default()
    };
    Some((allocation, parents))
}

fn collect(grid: &Grid, loads: &[LoadReq], q: Power, granted: usize) -> Option<Vec<Power>> {
    let spec = grid.spec();
    let port = spec.sources[0].port;
    let mut demand = vec![0_u64; spec.nodes];
    let mut seq = vec![None; spec.nodes];
    seq[port.node] = Some(port.seq);
    let mut ordered = true;
    for (id, req) in loads.iter().enumerate() {
        let p = req.port;
        if req.id != id
            || req.demand != q
            || p.tier > MAX_TIER
            || p.capacity() < q
            || grid.topology().load_status(req) != TermStatus::Ok
        {
            return None;
        }
        if id < granted {
            demand[p.node] = demand[p.node].checked_add(q)?;
        }
        // 同一节点的序号递增时不需要排序。乱序仍允许接入，但须核对唯一性。
        ordered &= seq[p.node].replace(p.seq).is_none_or(|last| last < p.seq);
    }
    if !ordered {
        let mut keys = Vec::with_capacity(loads.len() + 1);
        keys.push((port.node, port.seq));
        keys.extend(loads.iter().map(|r| (r.port.node, r.port.seq)));
        keys.sort_unstable();
        if keys.windows(2).any(|p| p[0] == p[1]) {
            return None;
        }
    }
    Some(demand)
}

fn paths(grid: &Grid, root: usize) -> Option<(Vec<usize>, Parents)> {
    let spec = grid.spec();
    let mut offsets = vec![0_usize; spec.nodes + 1];
    for edge in &spec.links {
        if edge.a == edge.b
            || !matches!(edge.kind, LinkKind::Cable { rated_tier } if rated_tier <= MAX_TIER)
            || !grid.topology().link_usable(edge)
        {
            return None;
        }
        offsets[edge.a] += 1;
        offsets[edge.b] += 1;
    }
    // 先求每段的末尾，再从后向前写入邻居，写完即得到每段的起点。
    let mut size = 0;
    for end in &mut offsets {
        size += *end;
        *end = size;
    }
    let mut adjacent = vec![0; size];
    for edge in &spec.links {
        offsets[edge.a] -= 1;
        offsets[edge.b] -= 1;
        adjacent[offsets[edge.a]] = edge.b;
        adjacent[offsets[edge.b]] = edge.a;
    }

    let mut depth = vec![usize::MAX; spec.nodes];
    let mut order = Vec::with_capacity(spec.nodes);
    depth[root] = 0;
    order.push(root);
    let mut head = 0;
    while head < order.len() {
        let at = order[head];
        head += 1;
        for &other in &adjacent[offsets[at]..offsets[at + 1]] {
            if depth[other] == usize::MAX {
                depth[other] = depth[at] + 1;
                order.push(other);
            }
        }
    }
    if order.len() != spec.nodes {
        return None;
    }

    // 原搜索从负载出发，同长时由靠近负载的第一条边决定。
    // 从电源搜索仅取距离，再按原边序选择每个节点的第一条降层边。
    let mut parents = vec![(root, usize::MAX); spec.nodes];
    for (id, edge) in spec.links.iter().enumerate() {
        let (a, b) = (edge.a, edge.b);
        if depth[a] > depth[b] && parents[a].1 == usize::MAX {
            parents[a] = (b, id);
        } else if depth[b] > depth[a] && parents[b].1 == usize::MAX {
            parents[b] = (a, id);
        }
    }
    Some((order, parents))
}

#[cfg(test)]
mod tests;
