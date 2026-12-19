//! 多电源环网按逐负载残量搜索逐字段核对，含断线后的长链。
use super::*;
use crate::GreedyAllocator;
use crate::{
    AllocInput, Allocator, FlowAllocator, GridSpec, Link, PageExecutor, Port, Source, SourceKind,
};

struct Reference<A>(A);
impl<A: Allocator> Allocator for Reference<A> {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        self.0.allocate(input)
    }
}

struct Pages;
impl PageExecutor for Pages {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        visit: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate().rev() {
            visit(i * size, page);
        }
    }
}

fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        seq,
        tier: 1,
        width: 8,
    }
}

fn cable(a: usize, b: usize) -> Link {
    Link {
        a,
        b,
        kind: LinkKind::Cable { rated_tier: 1 },
        capacity: 1_000,
    }
}

fn cycle(n: usize) -> Vec<Link> {
    (0..n).map(|a| cable(a, (a + 1) % n)).collect()
}

fn grid(n: usize, edges: Vec<Link>, supplies: &[(usize, Power, u8)]) -> Grid {
    let mut grid = Grid::new(GridSpec {
        nodes: n,
        links: edges,
        sources: supplies
            .iter()
            .enumerate()
            .map(|(i, &(node, _, priority))| Source {
                port: port(node, i as u32),
                kind: SourceKind::Free,
                max_output: Power::MAX,
                priority,
            })
            .collect(),
        stores: vec![],
    });
    for (i, &(_, output, _)) in supplies.iter().enumerate() {
        grid.set_free_output(i, output);
    }
    grid
}

fn loads(nodes: &[usize]) -> Vec<LoadReq> {
    nodes
        .iter()
        .enumerate()
        .map(|(id, &node)| LoadReq {
            id,
            port: port(node, id as u32),
            min_tier: 1,
            demand: 5,
        })
        .collect()
}

fn check(grid: &Grid, req: &[LoadReq]) -> (Allocation, Option<Ring>) {
    let fixed = grid.allocate(&Reference(GreedyAllocator), req);
    assert_eq!(greedy(grid, req).unwrap(), fixed);
    assert_eq!(grid.allocate(&GreedyAllocator, req), fixed);
    let exact = grid.allocate(&Reference(FlowAllocator), req);
    let fast = solve(grid, req).expect("expected an uncongested ring or chain");
    assert_eq!(fast.0, exact);
    fast
}

#[test]
fn source_order_split_grants_and_ties_starting_from_the_load() {
    // 负载 2 到 0 的两条路径等长。负载侧先遇到边 2->3，电源侧先遇到 0->1。
    let edges = vec![cable(0, 1), cable(2, 3), cable(1, 2), cable(3, 0)];
    let supplies = [(3, 15, 9), (0, 3, 1), (1, 2, 1)];
    let g = grid(4, edges, &supplies);
    let (a, _) = check(&g, &loads(&[2]));
    assert_eq!(a.source_out, [0, 3, 2]);
    assert_eq!(a.link_used, [0, 3, 2, 3]);
    let (a, _) = check(&g, &loads(&[0, 3, 1, 2, 0]));
    assert_eq!(a.source_out, [15, 3, 2]);
    assert_eq!(a.loads[4].wait, Wait::SourceShort);
}

#[test]
fn a_stable_vacant_slot_is_not_a_path_endpoint() {
    let g = grid(
        5,
        vec![cable(4, 2), cable(0, 2), cable(1, 4)],
        &[(0, 10, 1), (1, 15, 0)],
    );
    let (_, ring) = check(&g, &loads(&[0, 1, 4, 2, 0, 4]));
    assert!(ring.is_none());
    let single = grid(5, g.spec().links.clone(), &[(4, 15, 0)]);
    check(&single, &loads(&[0, 1, 2, 4]));
    assert!(solve(&g, &loads(&[3])).is_none());
    let invalid = grid(5, g.spec().links.clone(), &[(0, 10, 1), (3, 15, 0)]);
    assert!(solve(&invalid, &loads(&[0])).is_none());
}

#[test]
fn invalid_ports_and_incomplete_power_require_ordinary_dispatch() {
    let mut g = grid(4, cycle(4), &[(0, 6, 0), (1, 4, 0)]);
    let mut req = loads(&[0, 0, 2, 3]);
    // 第一台机器与源的序号相同；后续负载端口乱序但互异。
    req[0].port.seq = 8;
    check(&g, &req);
    req[0].port.seq = 0;
    check(&g, &req);
    req[1].port.seq = 0;
    assert!(solve(&g, &req).is_none());
    req[1].port.seq = 1;
    req[2].port.node = usize::MAX;
    assert!(solve(&g, &req).is_none());
    req[2].port.node = 2;
    req[3].demand = 4;
    assert!(solve(&g, &req).is_none());
    req[3].demand = 5;
    g.set_free_output(1, 3);
    assert!(solve(&g, &req).is_none());
    g.set_free_output(1, 0);
    g.set_free_output(0, 0);
    check(&g, &req);
}

#[test]
fn a_net_zero_flow_cannot_cancel_an_earlier_bottleneck() {
    let mut edges = cycle(3);
    edges[0].capacity = 4;
    let g = grid(3, edges, &[(0, 5, 0), (1, 5, 1)]);
    let req = loads(&[1, 0]);
    assert!(solve(&g, &req).is_none());
    assert!(greedy(&g, &req).is_none());
    // 第一次需借 1 点功率绕行。第二次反向通过，留下 1 点环流。
    assert_eq!(
        g.allocate(&Reference(FlowAllocator), &req).link_used,
        [1, 1, 1]
    );
}

#[test]
fn malformed_and_disconnected_lines_are_rejected() {
    let supplies = [(0, 5, 0), (1, 5, 0)];
    let req = loads(&[0, 1, 2]);
    for links in [
        vec![cable(0, 1), cable(2, 3)],
        vec![cable(0, 1), cable(0, 2), cable(0, 3)],
        vec![cable(0, 1), cable(1, 2), cable(2, 2)],
        vec![cable(0, 1), cable(0, 1), cable(2, 3), cable(3, 2)],
    ] {
        assert!(solve(&grid(4, links, &supplies), &req).is_none());
    }
    for kind in [
        LinkKind::Transformer { high_tier: 1 },
        LinkKind::Cable { rated_tier: 0 },
    ] {
        let mut edges = cycle(4);
        edges[2].kind = kind;
        assert!(solve(&grid(4, edges, &supplies), &req).is_none());
    }
}

#[test]
fn every_cut_matches_independent_dispatch_across_supply_and_edge_orders() {
    let mut state = 6_143_u64;
    let mut next = |limit| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 32) as usize % limit
    };
    for n in 2..=29 {
        for power in [0, 45, 90, 140] {
            let mut edges = cycle(n);
            for i in 0..n {
                if next(2) == 0 {
                    let e = &mut edges[i];
                    std::mem::swap(&mut e.a, &mut e.b);
                }
                edges.swap(i, next(i + 1));
            }
            let mut left = power;
            let mut supplies = Vec::new();
            for _ in 0..3 {
                let take = next(left + 1);
                left -= take;
                supplies.push((next(n), take as Power, next(3) as u8));
            }
            supplies.push((next(n), left as Power, 1));
            let req = loads(&(0..18).map(|_| next(n)).collect::<Vec<_>>());
            let (allocation, ring) = check(&grid(n, edges.clone(), &supplies), &req);
            let ring = ring.unwrap();
            for index in 0..n {
                let mut open = edges.clone();
                open.remove(index);
                let (expected, no_ring) = check(&grid(n, open, &supplies), &req);
                assert!(no_ring.is_none());
                assert_eq!(expected.loads, allocation.loads);
                assert_eq!(expected.source_out, allocation.source_out);
                let mut usage = Vec::new();
                ring.write_usage(Some(index), &mut usage, &Pages, 1 + next(n))
                    .unwrap();
                assert_eq!(usage, expected.link_used);
            }
        }
    }
}

#[test]
fn opposite_transfers_on_a_missing_edge_can_overload_the_detour() {
    // 负载 1 先取电源 0 的 5 点，负载 0 再取电源 1 的 5 点。
    // 环上净流全部为零。拆 0 号边后，绕行的第一笔就已超过边 2 的容量。
    let mut edges = cycle(4);
    edges[2].capacity = 4;
    let supplies = [(0, 5, 0), (1, 5, 1)];
    let req = loads(&[1, 0]);
    let closed = grid(4, edges.clone(), &supplies);
    let (flow, ring) = check(&closed, &req);
    assert_eq!(greedy(&closed, &req).unwrap().link_used, [10, 0, 0, 0]);
    assert_eq!(flow.link_used, [0; 4]);
    assert!(!ring.unwrap().can_open(0));
    edges.remove(0);
    let open = grid(4, edges, &supplies);
    let first = open.allocate(&Reference(FlowAllocator), &req[..1]);
    assert_eq!(first.source_out, [4, 1]);
    assert!(solve(&open, &req).is_none());
}

#[test]
fn a_retired_source_keeps_its_slot_after_replacement_and_a_cut() {
    let mut g = grid(6, cycle(6), &[(1, 10, 1), (4, 10, 0)]);
    let req = loads(&[0, 1, 2, 3]);
    let replacement = g.spec().sources[1];
    g.retire_source(1);
    let (a, _) = check(&g, &req);
    assert_eq!(a.source_out, [10, 0]);
    assert_eq!(a.loads[2].wait, Wait::SourceShort);

    let added = g.add_source(replacement);
    assert_eq!(added, 2);
    g.set_free_output(added, 10);
    let (a, ring) = check(&g, &req);
    assert_eq!(a.source_out, [10, 0, 10]);
    assert!(ring.is_some());
    assert_eq!(g.allocate_mesh(&req).unwrap().0, a);
    g.remove_cable(4).unwrap();
    let (chain, ring) = check(&g, &req);
    assert_eq!(chain.source_out, a.source_out);
    assert!(ring.is_none());

    // 有限越界编号并非已退休电源。
    g.set_source_node(1, 6);
    assert!(solve(&g, &req).is_none());
}
