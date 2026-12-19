//! 含环最短路同长时的选边和整批授予必须保持原有顺序。
use super::*;
use crate::{AllocInput, Allocator, FlowAllocator, GridSpec, Link, Port, Source, SourceKind};

// 保留默认的窗口开关，绕过 Grid 的合并路径，直接执行稳定的逐负载分配。
struct Reference;

impl Allocator for Reference {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        FlowAllocator.allocate(input)
    }
}

fn cable(a: usize, b: usize, capacity: Power) -> Link {
    Link {
        a,
        b,
        capacity,
        kind: LinkKind::Cable { rated_tier: 1 },
    }
}

fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        seq,
        tier: 1,
        width: 4,
    }
}

fn grid(nodes: usize, links: Vec<Link>, power: Power) -> Grid {
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources: vec![Source {
            port: port(0, 0),
            kind: SourceKind::Free,
            max_output: Power::MAX,
            priority: 0,
        }],
        stores: vec![],
    });
    grid.set_free_output(0, power);
    grid
}

fn loads(at: &[usize]) -> Vec<LoadReq> {
    at.iter()
        .enumerate()
        .map(|(id, &node)| LoadReq {
            id,
            port: port(node, (id + 1) as u32),
            min_tier: 1,
            demand: 5,
        })
        .collect()
}

#[test]
fn equal_paths_choose_the_first_edge_at_the_load_not_the_source() {
    // 从 0 出发会先到 1，但 3 出发时先经过 2。4 与 3 共享后段。
    let g = grid(
        5,
        vec![
            cable(0, 1, 10),
            cable(2, 3, 10),
            cable(1, 3, 10),
            cable(2, 0, 10),
            cable(4, 3, 5),
            cable(3, 2, 10),
        ],
        15,
    );
    let req = loads(&[3, 4, 0, 1]);
    let (a, parents) = solve(&g, &req).unwrap();
    assert_eq!(parents, [(0, usize::MAX), (0, 0), (0, 3), (2, 1), (3, 4)]);
    assert_eq!(a.link_used, [0, 10, 0, 10, 5, 0]);
    assert_eq!(a.loads[3].wait, Wait::SourceShort);
    assert_eq!(a, g.allocate(&Reference, &req));
}

#[test]
fn congestion_or_fractional_supply_needs_the_original_search() {
    let mut g = grid(3, vec![cable(0, 1, 5), cable(1, 2, 5), cable(2, 0, 5)], 10);
    let req = loads(&[1, 1]);
    assert_eq!(g.allocate(&Reference, &req).link_used, [5, 5, 5]);
    assert!(solve(&g, &req).is_none());
    g.set_free_output(0, 8);
    assert!(solve(&g, &req).is_none());
    for power in [5, 0] {
        g.set_free_output(0, power);
        assert_eq!(solve(&g, &req).unwrap().0, g.allocate(&Reference, &req));
    }
}

#[test]
fn verify_shared_and_unordered_ports_even_after_the_power_cut() {
    let g = grid(2, vec![cable(0, 1, 20)], 5);
    let mut req = loads(&[1, 1, 1]);
    req[0].port.seq = 4;
    assert_eq!(solve(&g, &req).unwrap().0, g.allocate(&Reference, &req));
    req[2].port.seq = 4;
    assert!(solve(&g, &req).is_none());
    req[2].port = port(0, 0);
    assert!(solve(&g, &req).is_none());
    req[2].port = port(2, 5);
    assert!(solve(&g, &req).is_none());
}

#[test]
fn reject_disconnected_or_ineligible_links() {
    let ring = vec![cable(0, 1, 20), cable(1, 2, 20), cable(2, 0, 20)];
    let req = loads(&[1, 2]);
    assert!(solve(&grid(4, ring.clone(), 10), &req).is_none());
    for bad in [
        cable(2, 2, 20),
        Link {
            kind: LinkKind::Cable { rated_tier: 0 },
            ..ring[0]
        },
        Link {
            kind: LinkKind::Cable {
                rated_tier: MAX_TIER + 1,
            },
            ..ring[0]
        },
        Link {
            kind: LinkKind::Transformer { high_tier: 1 },
            ..ring[0]
        },
    ] {
        let mut links = ring.clone();
        links.push(bad);
        assert!(solve(&grid(3, links, 10), &req).is_none());
    }
}

fn random(mut state: u64) -> impl FnMut(usize) -> usize {
    move |n| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 32) as usize % n
    }
}

#[test]
fn stable_paths_match_per_load_search_on_trees_and_meshes() {
    let mut next = random(1049);
    for nodes in 2..=32 {
        for extra in [0, 1, nodes] {
            let mut edges: Vec<_> = (1..nodes).map(|i| cable(i, next(i), 120)).collect();
            for _ in 0..extra {
                let from = next(nodes);
                edges.push(cable(from, (from + 1 + next(nodes - 1)) % nodes, 120));
            }
            for i in 1..edges.len() {
                edges.swap(i, next(i + 1));
            }
            let mut g = grid(nodes, edges, 120);
            g.set_source_node(0, next(nodes));
            let req = loads(&(0..20).map(|_| next(nodes)).collect::<Vec<_>>());
            for output in [0, 35, 100, 111, Power::MAX] {
                g.set_free_output(0, output);
                let (a, _) = solve(&g, &req).unwrap();
                assert_eq!(a, g.allocate(&Reference, &req));
            }
        }
    }
}

struct ReversePages;

impl crate::PageExecutor for ReversePages {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate().rev() {
            f(i * size, page);
        }
    }
}

fn check_topology(actual: &Grid, rebuilt: &Grid) {
    assert_eq!(actual.spec().links, rebuilt.spec().links);
    let (a, b) = (actual.topology(), rebuilt.topology());
    assert_eq!(a.segment_of, b.segment_of);
    assert_eq!(a.segment_tier, b.segment_tier);
    assert_eq!(a.source_status, b.source_status);
    assert_eq!(a.store_status, b.store_status);
}

#[test]
fn cutting_and_restoring_each_edge_matches_independent_rebuilds() {
    let mut next = random(793);
    for nodes in 2..=24 {
        // 先造环（长度 2 即平行边），再随机挂树枝，打乱端点方向与边序。
        for cycle in [2, 2 + next(nodes - 1), nodes] {
            let mut links: Vec<_> = (0..cycle).map(|i| cable(i, (i + 1) % cycle, 120)).collect();
            links.extend((cycle..nodes).map(|i| cable(i, next(i), 120)));
            for i in 0..nodes {
                if next(2) == 0 {
                    let edge = &mut links[i];
                    std::mem::swap(&mut edge.a, &mut edge.b);
                }
                links.swap(i, next(i + 1));
            }
            let root = next(nodes);
            let power = [35, 100][next(2)];
            let req = loads(&(0..20).map(|_| next(nodes)).collect::<Vec<_>>());
            let rebuild = |edges| {
                let mut g = grid(nodes, edges, power);
                g.set_source_node(0, root);
                g
            };
            let closed = rebuild(links.clone());
            let expected = closed.allocate(&Reference, &req);
            let mut certified = closed.clone();
            let (allocation, ring) = certified.allocate_mesh(&req).unwrap();
            assert_eq!(allocation, expected);
            let ring = ring.unwrap();
            let mut usage = vec![Power::MAX; nodes + 2];
            for (cut, edge) in links.iter().enumerate() {
                let mut edited = certified.clone();
                let mut remaining = links.clone();
                assert_eq!(edited.remove_cable(cut).unwrap(), remaining.remove(cut));
                let rebuilt = rebuild(remaining);
                check_topology(&edited, &rebuilt);
                // 完整路由也必须立即看见新边序，不能只校验电压分区。
                let full = rebuilt.allocate(&Reference, &req);
                assert_eq!(edited.allocate(&Reference, &req), full);
                assert_eq!(ring.can_open(cut), edge.a < cycle && edge.b < cycle);
                let size = 1 + next(nodes + 1);
                if ring.can_open(cut) {
                    ring.write_usage(Some(cut), &mut usage, &ReversePages, size)
                        .unwrap();
                    assert_eq!(usage, full.link_used);
                    assert_eq!(allocation.loads, full.loads);
                    assert_eq!(allocation.source_out, full.source_out);
                }
                edited.insert_cable(cut, *edge).unwrap();
                check_topology(&edited, &closed);
                assert_eq!(edited.allocate(&Reference, &req), expected);
                ring.write_usage(None, &mut usage, &ReversePages, size)
                    .unwrap();
                assert_eq!(usage, expected.link_used);
            }
        }
    }
}

#[test]
fn rejected_writes_leave_previous_usage_untouched() {
    let mut g = grid(3, vec![cable(0, 1, 5), cable(1, 2, 5), cable(2, 0, 5)], 10);
    let (_, ring) = g.allocate_mesh(&loads(&[1, 2])).unwrap();
    let ring = ring.unwrap();
    let mut usage = vec![88, 99];
    // 拆 0 号边会让 2 号边过载，拆 1 号边则可继续供电。
    assert!(ring.can_open(1));
    for (cut, size) in [(None, 0), (Some(1), 0), (Some(3), 2), (Some(0), 2)] {
        assert!(ring
            .write_usage(cut, &mut usage, &ReversePages, size)
            .is_err());
        assert_eq!(usage, [88, 99]);
    }
}

#[test]
fn replacing_a_network_invalidates_old_connectivity_evidence() {
    let mut g = grid(3, vec![cable(0, 1, 5), cable(1, 2, 5), cable(2, 0, 5)], 10);
    assert!(g.allocate_mesh(&loads(&[1, 2])).unwrap().1.is_some());
    // 0 号边从环边变为桥，拆除后电源应与其余节点隔离。
    let mut links = vec![cable(0, 1, 5), cable(1, 2, 5), cable(2, 1, 5)];
    g.set_network(3, links.clone());
    assert_eq!(g.remove_cable(0).unwrap(), links.remove(0));
    check_topology(&g, &grid(3, links, 10));
}
