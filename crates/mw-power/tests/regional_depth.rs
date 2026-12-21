//! 深树路径限流：相同容量优先报告近端、分叉共享干线、索引前后的批准必须连续。
#[allow(dead_code)]
mod common;
use common::{cable, free, load};
use mw_power::{Allocation, Grid, GridSpec, Link, LoadReq, PageExecutor, RegionalGrid, Wait};
use std::sync::Arc;

struct Serial;

impl PageExecutor for Serial {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate() {
            f(i * size, page);
        }
    }
}

fn grid(links: Vec<Link>, root: usize, supply: u64) -> Grid {
    let mut grid = Grid::new(GridSpec {
        nodes: links.len() + 1,
        links,
        sources: vec![free(root, 7, 255, 0, 0, u64::MAX)],
        stores: vec![],
    });
    grid.set_free_output(0, supply);
    grid
}

fn dispatch(grid: &Grid, loads: &[LoadReq]) -> Arc<Allocation> {
    let mut out = Arc::default();
    let mut plan = RegionalGrid::default();
    let result = plan
        .update(grid, 1, |_| (loads, &[], true), &mut out, &Serial)
        .unwrap();
    if out
        .loads
        .iter()
        .any(|r| matches!(r.wait, Wait::Link(_) | Wait::PortLimit))
    {
        assert_eq!(result, usize::MAX);
    } else {
        assert_eq!(
            result,
            out.loads.iter().take_while(|r| r.granted != 0).count()
        );
    }
    out
}

#[test]
fn hundred_thousand_terminals_at_end_of_hundred_thousand_edges() {
    let n = 100_000;
    let mut links = (0..n)
        .map(|i| cable(i, i + 1, 7, u64::MAX))
        .collect::<Vec<_>>();
    links[12].capacity = 650_003;
    links[n - 2].capacity = 650_003;
    let g = grid(links, 0, 1_000_000);
    let loads = (0..n).map(|i| load(i, n, 7, 1, 10)).collect::<Vec<_>>();
    let out = dispatch(&g, &loads);
    assert_eq!(out.source_out, [650_000]);
    assert!(out.link_used.iter().all(|&p| p == 650_000));
    assert!(out.loads[..65_000]
        .iter()
        .all(|r| r.granted == 10 && r.wait == Wait::None));
    assert!(out.loads[65_000..]
        .iter()
        .all(|r| r.granted == 0 && r.wait == Wait::Link(n - 2)));
}

#[test]
fn shared_trunk_ties_and_exact_remaining_supply_respect_priority() {
    let mut links = (0..120)
        .map(|i| cable(i, i + 1, 7, 10_000))
        .collect::<Vec<_>>();
    links.extend((0..70).map(|i| cable(if i == 0 { 70 } else { 120 + i }, 121 + i, 7, 10_000)));
    links[44].capacity = 1_007;
    links[75].capacity = 607;
    links[184].capacity = 407;
    let mut g = grid(links, 0, 10_000);
    let loads = (0..300)
        .map(|i| load(i, if i % 2 == 0 { 120 } else { 190 }, 7, 1, 10))
        .collect::<Vec<_>>();
    let out = dispatch(&g, &loads);
    assert_eq!(out.source_out, [1_000]);
    assert_eq!(out.link_used[44], 1_000);
    assert_eq!(out.link_used[75], 600);
    assert_eq!(out.link_used[184], 400);
    assert_eq!(out.loads[200].wait, Wait::Link(75));
    assert_eq!(out.loads[201].wait, Wait::Link(184));
    assert_eq!(*out, g.dispatch(&loads));
    g.set_free_output(0, 1007);
    let out = dispatch(&g, &loads);
    assert_eq!(out.loads[200].wait, Wait::SourceShort);
    assert_eq!(*out, g.dispatch(&loads));
}

#[test]
fn terminals_inside_chains_and_random_branches_match_per_load_routes() {
    let mut seed = 404u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize % n
    };
    for _ in 0..16 {
        let mut links = (0..180)
            .map(|i| cable(i + 1, i, 7, 2000 + next(600) as u64))
            .collect::<Vec<_>>();
        for i in 181..260 {
            links.push(cable(next(90), i, 7, next(200) as u64));
        }
        let g = grid(links, 180, 1700 + next(2200) as u64);
        let loads = (0..600)
            .map(|i| {
                let mut req = load(i, next(260), 7, 1, 7);
                if next(50) == 0 {
                    req.port.width = 0;
                }
                req
            })
            .collect::<Vec<_>>();
        let out = dispatch(&g, &loads);
        assert_eq!(*out, g.dispatch(&loads));
    }
}
