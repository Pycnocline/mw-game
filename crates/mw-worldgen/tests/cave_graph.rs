//! `#2803` 洞穴主干连通图、对称桥边与廊道纵坡/净空定量测试。

use std::collections::{BTreeMap, BTreeSet};

use mw_worldgen::cave_graph::{
    bridge_edge, collect_edges_for_regions, diagonal_loop_open, edges_for_aabb, neighborhood_edges,
    point_in_corridor, region_mst_edges, region_nodes, sample_edge_points, slope_ok, CaveEdge,
    CaveNode, CaveNodeId, ResolvedEdge,
};
use mw_worldgen::cave_mask::CaveKind;
use mw_worldgen::hash::{below, hash2_versioned};

fn shuffle(items: &mut [(i64, i64)], rng_seed: u64) {
    let n = items.len();
    for i in (1..n).rev() {
        let j = below(
            hash2_versioned(2, rng_seed as i64, 0xE1F, i as i64, n as i64),
            (i + 1) as u64,
        );
        items.swap(i, j as usize);
    }
}

#[test]
fn hundred_random_load_orders_yield_bitwise_identical_edges() {
    let seed = 20_260_420;
    let base: Vec<_> = (-2..=2)
        .flat_map(|rz| (-2..=2).map(move |rx| (rx, rz)))
        .collect();
    let expected = collect_edges_for_regions(seed, &base);
    assert!(!expected.is_empty());
    assert!(expected.iter().all(|e| e.a < e.b));
    assert!(expected
        .iter()
        .all(|e| (4..=6).contains(&e.width) && (4..=6).contains(&e.height)));
    for round in 0..100_u64 {
        let mut order = base.clone();
        shuffle(&mut order, round * 7919 + 13);
        assert_eq!(
            collect_edges_for_regions(seed, &order),
            expected,
            "round {round}"
        );
    }
}

#[test]
fn every_2x2_adjacent_region_subgraph_is_connected() {
    for seed in [7_i64, 42, -999] {
        for bz in -3..=2 {
            for bx in -3..=2 {
                let rs = [(bx, bz), (bx + 1, bz), (bx, bz + 1), (bx + 1, bz + 1)];
                let mut nodes = Vec::new();
                let mut edges = Vec::new();
                for &(rx, rz) in &rs {
                    nodes.extend(region_nodes(seed, rx, rz).into_iter().map(|n| n.id));
                    edges.extend(region_mst_edges(seed, rx, rz).into_iter().map(|r| r.edge));
                }
                for i in 0..rs.len() {
                    for j in (i + 1)..rs.len() {
                        if let Some(r) = bridge_edge(seed, rs[i], rs[j]) {
                            edges.push(r.edge);
                        }
                    }
                }
                let idx: BTreeMap<_, _> =
                    nodes.iter().enumerate().map(|(i, &id)| (id, i)).collect();
                let mut parent: Vec<usize> = (0..nodes.len()).collect();
                let find = |p: &mut [usize], mut x: usize| {
                    while p[x] != x {
                        p[x] = p[p[x]];
                        x = p[x];
                    }
                    x
                };
                for e in edges {
                    let (ra, rb) = (find(&mut parent, idx[&e.a]), find(&mut parent, idx[&e.b]));
                    if ra != rb {
                        parent[ra] = rb;
                    }
                }
                let roots: BTreeSet<_> = (0..nodes.len()).map(|i| find(&mut parent, i)).collect();
                assert_eq!(roots.len(), 1, "seed={seed} base=({bx},{bz})");
            }
        }
    }
}

#[test]
fn diagonal_loop_gate_is_symmetric_and_near_25_percent() {
    let (mut open, mut total) = (0usize, 0usize);
    for rz in -10..10 {
        for rx in -10..10 {
            let (a, b) = ((rx, rz), (rx + 1, rz + 1));
            let ab = diagonal_loop_open(42, a, b);
            assert_eq!(ab, diagonal_loop_open(42, b, a));
            assert_eq!(
                bridge_edge(42, a, b).map(|r| r.edge),
                bridge_edge(42, b, a).map(|r| r.edge)
            );
            open += usize::from(ab);
            total += 1;
        }
    }
    let pct = open * 100 / total;
    assert!((15..=35).contains(&pct), "open={open}/{total}");
}

#[test]
fn corridor_slope_and_clearance_meet_hard_bounds() {
    for r in neighborhood_edges(42, 0, 0) {
        let pts = sample_edge_points(&r);
        assert!(pts.len() >= 2 && pts.windows(2).all(|w| slope_ok(w[0], w[1])));
    }
    let mk = |local, y, kind| CaveNode {
        id: CaveNodeId {
            rx: 0,
            rz: 0,
            local,
        },
        x: 100,
        y,
        z: 100,
        kind,
        radius: 8,
    };
    let (a, b) = (
        mk(0, 10, CaveKind::A2Travertine),
        mk(1, 46, CaveKind::A3CollapseDome),
    );
    let steep = ResolvedEdge {
        edge: CaveEdge {
            a: a.id,
            b: b.id,
            ctrl: [100, 28, 100],
            width: 4,
            height: 4,
        },
        from: a,
        to: b,
    };
    let pts = sample_edge_points(&steep);
    assert!(pts.len() >= 3 && pts.windows(2).all(|w| slope_ok(w[0], w[1])));

    let flat = CaveEdge {
        a: a.id,
        b: b.id,
        ctrl: [108, 24, 100],
        width: 4,
        height: 4,
    };
    let flat_pts = [[100, 24, 100], [116, 24, 100]];
    assert!(!point_in_corridor(&flat, &flat_pts, 108, 22, 100, 3));
    let clear_h = (20..=30)
        .filter(|&y| point_in_corridor(&flat, &flat_pts, 108, y, 100, 0))
        .count();
    let clear_w = (95..=105)
        .filter(|&z| point_in_corridor(&flat, &flat_pts, 108, 24, z, 0))
        .count();
    assert!(clear_h >= 4 && clear_w >= 4, "h={clear_h} w={clear_w}");
    assert!(edges_for_aabb(42, 0, 120, 0, 15, 135, 15).is_empty());
}
