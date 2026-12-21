//! 容量证明不成立时，沿唯一供电路径逐项裁决。拒绝的负载不预留任何容量。
mod paths;
use super::{page::Input, tree::Tree};
use crate::{Allocation, Grid, LoadResult, Power, Wait};
use paths::Paths;
use std::collections::BTreeMap;

pub(super) fn allocate(
    grid: &Grid,
    tree: &Tree,
    rows: &[Input<'_>],
    mut supply: Power,
    q: Power,
    len: usize,
) -> (Allocation, usize) {
    let links = &grid.spec().links;
    let mut used = vec![0; links.len()];
    // 浅树直接走父指针。总访边次数超过线性预算时保留已分配流量，转重链索引。
    let mut budget = links
        .len()
        .saturating_mul(4)
        .saturating_add(len.saturating_mul(8));
    let mut paths = None;
    let mut ports = BTreeMap::new();
    let mut results = Vec::with_capacity(len);
    let mut irregular = false;
    let mut count = 0;
    for i in 0..2 {
        for req in rows.iter().flat_map(|row| row.groups[i]) {
            let port = req.port;
            let available = ports
                .entry((port.node, port.seq))
                .or_insert_with(|| port.capacity());
            let wait = if *available < q {
                Wait::PortLimit
            } else if let Some(index) = paths.as_mut() {
                Paths::reserve(index, tree, port.node, q, supply)
            } else {
                let mut amount = supply.min(q);
                let mut node = port.node;
                let mut reason = Wait::SourceShort;
                // 余量相等时电源优先，其次是离负载最近的边。
                while amount > 0 {
                    let Some((upstream, edge)) = tree.upstream(node) else {
                        break;
                    };
                    budget = budget.saturating_sub(1);
                    let free = links[edge].capacity - used[edge];
                    if free < amount {
                        amount = free;
                        reason = Wait::Link(edge);
                    }
                    node = upstream;
                }
                if amount == q {
                    let mut node = port.node;
                    while let Some((upstream, edge)) = tree.upstream(node) {
                        used[edge] += q;
                        node = upstream;
                    }
                    reason = Wait::None;
                }
                if budget == 0 {
                    paths = Some(Paths::build(grid, tree, &used));
                }
                reason
            };
            let granted = if wait == Wait::None {
                *available -= q;
                supply -= q;
                count += 1;
                q
            } else {
                0
            };
            irregular |= matches!(wait, Wait::Link(_) | Wait::PortLimit);
            results.push(LoadResult {
                id: results.len(),
                granted,
                wait,
            });
        }
    }
    if let Some(index) = paths {
        index.write(grid, &mut used);
    }
    let allocation = Allocation {
        loads: results,
        source_out: vec![count as Power * q],
        link_used: used,
        ..Allocation::default()
    };
    (allocation, if irregular { usize::MAX } else { count })
}
