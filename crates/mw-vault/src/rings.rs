//! 有向图里处在环上的点。一次深度优先遍历，不用递归，长链也不会耗尽调用栈。

use std::collections::{BTreeMap, BTreeSet};

type Edges = BTreeMap<u32, BTreeSet<u32>>;

struct Visit<'a> {
    node: u32,
    order: usize,
    low: usize,
    next: std::collections::btree_set::Iter<'a, u32>,
}

/// 能沿边回到自己的点。只通向环、或只从环上出来的点不算。
pub(crate) fn on_ring(edges: &Edges) -> BTreeSet<u32> {
    static NONE: BTreeSet<u32> = BTreeSet::new();
    // 已访问的点：序号，以及是否还在未归组的栈里。
    let mut seen: BTreeMap<u32, (usize, bool)> = BTreeMap::new();
    let mut open: Vec<u32> = Vec::new();
    let mut path: Vec<Visit<'_>> = Vec::new();
    let mut out = BTreeSet::new();
    for &root in edges.keys() {
        let mut enter = (!seen.contains_key(&root)).then_some(root);
        loop {
            if let Some(node) = enter.take() {
                let order = seen.len();
                seen.insert(node, (order, true));
                open.push(node);
                path.push(Visit {
                    node,
                    order,
                    low: order,
                    next: edges.get(&node).unwrap_or(&NONE).iter(),
                });
            }
            let Some(top) = path.last_mut() else { break };
            if let Some(&to) = top.next.next() {
                match seen.get(&to) {
                    None => enter = Some(to),
                    Some(&(order, true)) => top.low = top.low.min(order),
                    Some(_) => {}
                }
                if to == top.node {
                    out.insert(to);
                }
                continue;
            }
            let (node, order, low) = (top.node, top.order, top.low);
            path.pop();
            if let Some(up) = path.last_mut() {
                up.low = up.low.min(low);
            }
            if low < order {
                continue;
            }
            // `node` 是一组互相可达的点里最先访问的，栈上从它起都属于这一组。
            let at = open.iter().rposition(|&n| n == node).unwrap_or(0);
            let group = open.split_off(at);
            for n in &group {
                if let Some(s) = seen.get_mut(n) {
                    s.1 = false;
                }
            }
            if group.len() > 1 {
                out.extend(group);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reaches_itself(edges: &Edges, from: u32) -> bool {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<u32> = edges.get(&from).into_iter().flatten().copied().collect();
        while let Some(n) = stack.pop() {
            if n == from {
                return true;
            }
            if seen.insert(n) {
                stack.extend(edges.get(&n).into_iter().flatten().copied());
            }
        }
        false
    }

    #[test]
    fn matches_a_search_from_every_node() {
        let mut seed = 0x1083_u64;
        let mut draw = |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((seed >> 32) % n) as u32
        };
        for _ in 0..3_000 {
            let nodes = 1 + draw(12);
            let mut edges = Edges::new();
            for _ in 0..draw(u64::from(nodes) * 2 + 1) {
                let (a, b) = (draw(u64::from(nodes)), draw(u64::from(nodes)));
                edges.entry(a).or_default().insert(b);
            }
            let slow: BTreeSet<u32> = (0..nodes).filter(|&n| reaches_itself(&edges, n)).collect();
            assert_eq!(on_ring(&edges), slow, "{edges:?}");
        }
    }

    #[test]
    fn a_node_between_two_rings_stays_out_and_long_chains_are_safe() {
        let two = Edges::from([
            (1, BTreeSet::from([2])),
            (2, BTreeSet::from([1, 3])),
            (3, BTreeSet::from([4])),
            (4, BTreeSet::from([5])),
            (5, BTreeSet::from([4])),
        ]);
        assert_eq!(on_ring(&two), BTreeSet::from([1, 2, 4, 5]));
        let mut chain: Edges = (0..100_000).map(|n| (n, BTreeSet::from([n + 1]))).collect();
        assert!(on_ring(&chain).is_empty());
        chain.insert(100_000, BTreeSet::from([0]));
        assert_eq!(on_ring(&chain).len(), 100_001);
    }
}
