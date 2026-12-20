//! 经真实 Grid 编辑路径验证环网窗口。小图逐项对比独立的残量搜索。
use mw_power::{
    Allocation, Allocator, FlowAllocator, Grid, GridSpec, Link, LinkKind, LoadReq, PageExecutor,
    Port, RegionalLoop, Source, SourceKind,
};
use std::sync::Arc;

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

fn port(node: usize, seq: usize) -> Port {
    Port {
        node,
        seq: seq as u32,
        tier: 7,
        width: 255,
    }
}

fn ring(n: usize, outputs: &[u64]) -> Grid {
    let mut grid = Grid::new(GridSpec {
        nodes: n,
        links: (0..n)
            .map(|a| Link {
                a,
                b: (a + 1) % n,
                kind: LinkKind::Cable { rated_tier: 7 },
                capacity: 2_000_000,
            })
            .collect(),
        sources: (0..outputs.len())
            .map(|i| Source {
                port: port(i * n / outputs.len(), i),
                kind: SourceKind::Free,
                priority: (i % 2 == 0).into(),
                max_output: u64::MAX,
            })
            .collect(),
        stores: vec![],
    });
    for (i, &watts) in outputs.iter().enumerate() {
        grid.set_free_output(i, watts);
    }
    grid
}

fn loads(nodes: impl IntoIterator<Item = usize>) -> Vec<LoadReq> {
    nodes
        .into_iter()
        .enumerate()
        .map(|(id, node)| LoadReq {
            id,
            port: port(node, id + 100),
            min_tier: 0,
            demand: 5,
        })
        .collect()
}

fn reference(grid: &Grid, req: &[LoadReq]) -> Allocation {
    FlowAllocator.allocate(&grid.allocation_input(req))
}

fn start(grid: &mut Grid, req: &[LoadReq]) -> (RegionalLoop, Arc<Allocation>) {
    let mut dispatch = RegionalLoop::default();
    let mut out = Arc::default();
    assert_eq!(
        dispatch.update(grid, 1, |_| (&[], req, true), &mut out, &Pages),
        Some(req.len())
    );
    (dispatch, out)
}

#[test]
fn each_cut_reclose_and_whole_cable_match_residual_search() {
    let mut grid = ring(12, &[11, 7, 9, 3]);
    let req = loads([2, 2, 4, 7, 0, 8]);
    let (mut dispatch, mut out) = start(&mut grid, &req);
    assert_eq!(dispatch.regions(), 4);
    assert_eq!(dispatch.touched(), 4);
    let original = out.clone();
    assert_eq!(*original, reference(&grid, &req));
    for i in (0..12).map(|i| i * 7 % 12) {
        let edge = grid.remove_cable(i).unwrap();
        assert!(dispatch.rewire(&grid, &mut out, &Pages));
        assert_eq!(dispatch.touched(), 0);
        assert_eq!(*out, reference(&grid, &req));
        grid.insert_cable(i, edge).unwrap();
        assert!(dispatch.rewire(&grid, &mut out, &Pages));
        assert_eq!(out, original);
    }
    assert!(grid.unplug_cable_block(11, [10, 11]));
    assert!(dispatch.rewire(&grid, &mut out, &Pages));
    assert_eq!(*out, reference(&grid, &req));
    assert!(grid.restore_cable_block(11, [10, 11]));
    assert!(dispatch.rewire(&grid, &mut out, &Pages));
    assert_eq!(*original, reference(&grid, &req));
    assert_eq!(out, original);
}

#[test]
fn priority_prefix_and_reorder_across_pages() {
    let mut grid = ring(10, &[13, 7]);
    let req = loads([1, 6, 4, 9, 7, 9]);
    let mut dispatch = RegionalLoop::default();
    let mut out = Arc::default();
    for order in [[0, 3, 1, 2, 4, 5], [1, 3, 0, 2, 4, 5]] {
        let mut expected = order.map(|i| req[i]);
        let page = |i| {
            let start = 2 + i * 2;
            (&expected[i..i + 1], &expected[start..start + 2], true)
        };
        assert_eq!(
            dispatch.update(&mut grid, 2, page, &mut out, &Pages),
            Some(4)
        );
        for (id, row) in expected.iter_mut().enumerate() {
            row.id = id;
        }
        assert_eq!(*out, reference(&grid, &expected));
        let edge = grid.remove_cable(2).unwrap();
        assert!(dispatch.rewire(&grid, &mut out, &Pages));
        assert_eq!(*out, reference(&grid, &expected));
        grid.insert_cable(2, edge).unwrap();
    }
}

#[test]
fn stale_evidence_and_non_equivalent_edits_fail_closed() {
    let mut grid = ring(10, &[10, 10]);
    let req = loads([1, 6, 4, 9]);
    let (mut dispatch, mut out) = start(&mut grid, &req);
    let old = out.clone();
    let mut other = Arc::new((*old).clone());
    assert!(!dispatch.rewire(&grid, &mut other, &Pages));
    let mut altered = grid.clone();
    altered.set_free_output(0, 9);
    assert!(!dispatch.rewire(&altered, &mut out, &Pages));
    let mut split = grid.clone();
    split.remove_cable(1).unwrap();
    split.remove_cable(2).unwrap();
    assert!(!dispatch.rewire(&split, &mut out, &Pages));

    let mut changed = grid.remove_cable(1).unwrap();
    changed.capacity = 0;
    grid.insert_cable(1, changed).unwrap();
    assert!(!dispatch.rewire(&grid, &mut out, &Pages));
    assert!(Arc::ptr_eq(&old, &out));
}

#[test]
fn insufficient_headroom_falls_back_before_mutation() {
    let mut grid = ring(8, &[5, 5]);
    let mut edges = grid.spec().links.clone();
    for edge in &mut edges {
        edge.capacity = 5;
    }
    grid.set_network(8, edges);
    let req = loads([5, 7]);
    let (mut dispatch, mut out) = start(&mut grid, &req);
    let held = out.clone();
    grid.remove_cable(4).unwrap();
    assert!(!dispatch.rewire(&grid, &mut out, &Pages));
    assert!(Arc::ptr_eq(&held, &out));
    assert_ne!(*out, reference(&grid, &req));
}

#[test]
fn random_edits_keep_the_same_hundred_thousand_grants() {
    let mut grid = ring(1_000, &[62_500; 8]);
    let req = loads((0..100_000).map(|i| i / 100));
    let (mut dispatch, mut out) = start(&mut grid, &req);
    let records = out.loads.as_ptr();
    assert_eq!(dispatch.regions(), 8);
    let mut seed = 17_u32;
    for step in 0..100 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let i = seed as usize % 1000;
        let edge = grid.remove_cable(i).unwrap();
        assert!(dispatch.rewire(&grid, &mut out, &Pages));
        if step % 25 == 0 {
            assert_eq!(*out, grid.dispatch(&req));
        }
        grid.insert_cable(i, edge).unwrap();
        assert_eq!(
            dispatch.update(&mut grid, 1, |_| (&[], &req, false), &mut out, &Pages),
            Some(req.len())
        );
        assert_eq!(records, out.loads.as_ptr());
        assert_eq!(dispatch.touched(), 0);
    }
    assert_eq!(*out, grid.dispatch(&req));
}

#[test]
fn unpublished_restore_can_precede_a_different_cut() {
    let mut grid = ring(12, &[15, 15]);
    let req = loads([2, 2, 4, 7, 0, 8]);
    let (mut dispatch, mut out) = start(&mut grid, &req);
    let closed = out.link_used.as_ptr();
    for i in [1, 7, 8, 8, 9, 1] {
        let edge = grid.remove_cable(i).unwrap();
        assert!(dispatch.rewire(&grid, &mut out, &Pages));
        assert_eq!(*out, reference(&grid, &req));
        grid.insert_cable(i, edge).unwrap();
    }
    assert!(dispatch.rewire(&grid, &mut out, &Pages));
    assert_eq!(*out, reference(&grid, &req));
    assert_eq!(out.link_used.as_ptr(), closed);
}
