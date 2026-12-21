//! 径向网分区与完整分配对照，含跨区顺序、瓶颈、旧快照和线路重接。
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;
use std::sync::Arc;

struct Reverse;

impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (index, part) in data.chunks_mut(size).enumerate().rev() {
            f(index * size, part);
        }
    }
}

fn radial(links: Vec<Link>, tier: u8, root: usize) -> Grid {
    Grid::new(GridSpec {
        nodes: links.len() + 1,
        links,
        sources: vec![free(root, tier, 255, 1, 0, u64::MAX)],
        stores: vec![],
    })
}

type Row = (Vec<LoadReq>, usize, bool);

#[derive(Default)]
struct Driver {
    grid: RegionalGrid,
    out: Arc<Allocation>,
}

impl Driver {
    fn update(&mut self, grid: &Grid, rows: &[Row], fixed: bool) -> Option<usize> {
        let page = |i: usize| {
            let (loads, split, dirty) = &rows[i];
            (&loads[..*split], &loads[*split..], *dirty)
        };
        if fixed {
            self.grid
                .update_partition(grid, rows.len(), page, &mut self.out, &Reverse)
        } else {
            self.grid
                .update(grid, rows.len(), page, &mut self.out, &Reverse)
        }
    }

    fn verify(&mut self, grid: &Grid, rows: &[Row], fixed: bool) {
        let mut loads: Vec<_> = rows
            .iter()
            .flat_map(|(v, n, _)| &v[..*n])
            .chain(rows.iter().flat_map(|(v, n, _)| &v[*n..]))
            .copied()
            .collect();
        for (id, req) in loads.iter_mut().enumerate() {
            req.id = id;
        }
        let expected = grid.dispatch(&loads);
        let partial = expected
            .loads
            .iter()
            .any(|r| matches!(r.wait, Wait::PortLimit | Wait::Link(_)));
        let count = expected.loads.iter().take_while(|r| r.granted > 0).count();
        assert_eq!(
            self.update(grid, rows, fixed),
            Some(if partial { usize::MAX } else { count })
        );
        assert_eq!(*self.out, expected);
    }
}

#[test]
fn terminal_forks_form_hundred_regions_in_large_tree_and_one_incoming_delta() {
    let links = (1..=1110)
        .map(|n| cable(n, (n - 1) / 10, 7, 1_000_000))
        .collect();
    let mut g = radial(links, 7, 0);
    let mut driver = Driver::default();
    let mut rows = (0..100)
        .map(|region| {
            let requests = (0..1000)
                .map(|i| load(i, 111 + region * 10 + i / 100, 7, 1, 10))
                .collect();
            (requests, 0, true)
        })
        .collect::<Vec<Row>>();
    g.set_free_output(0, 1_000_000);
    driver.verify(&g, &rows, true);
    assert_eq!(driver.grid.regions(), 100);
    assert_eq!(driver.grid.touched(), 100);
    let prior = driver.out.clone();
    for (requests, split, _) in &mut rows {
        requests.reverse();
        *split = 400;
    }
    driver.verify(&g, &rows, true);
    assert!(Arc::ptr_eq(&prior, &driver.out));
    assert_eq!(driver.grid.touched(), 0);
    g.set_free_output(0, 999_996);
    driver.verify(&g, &rows, true);
    assert_eq!(prior.source_out, [1_000_000]);
    assert_eq!(driver.grid.touched(), 1);
    assert_eq!(driver.out.link_used[9], 99_990);
}

#[test]
fn direct_branches_have_sparse_summary_and_follow_priority_shifts() {
    let mut g = radial((1..=100_000).map(|n| cable(0, n, 7, 7)).collect(), 7, 0);
    let mut driver = Driver::default();
    let mut rows = (0..100)
        .map(|i| {
            let requests = (1..=1000).map(|j| load(1, 1000 * i + j, 7, 1, 7)).collect();
            (requests, 0, false)
        })
        .collect::<Vec<Row>>();
    g.set_free_output(0, 350_000);
    driver.verify(&g, &rows, true);
    assert_eq!(driver.grid.regions(), 100_000);
    assert_eq!(driver.grid.touched(), 50_000);
    rows[90].1 = 1;
    rows[90].2 = true;
    driver.verify(&g, &rows, true);
    assert_eq!(driver.grid.touched(), 2);
    let snapshot = driver.out.clone();
    driver.out = Arc::default();
    driver.verify(&g, &rows, true);
    assert_eq!(snapshot, driver.out);
}

#[test]
fn bottlenecks_respect_shared_ports_ties_and_rollback() {
    let mut g = radial(
        vec![cable(1, 3, 0, 12), cable(1, 2, 0, 12), cable(0, 3, 0, 200)],
        0,
        3,
    );
    let mut driver = Driver::default();
    let mut rows = vec![
        (vec![load(0, 2, 0, 1, 7), load(1, 2, 0, 1, 7)], 1, true),
        (vec![load(0, 2, 0, 2, 7), load(2, 0, 0, 1, 7)], 1, true),
    ];
    g.set_free_output(0, 100);
    driver.verify(&g, &rows, false);
    assert_eq!(driver.out.loads[1].wait, Wait::PortLimit);
    assert_eq!(driver.out.loads[2].wait, Wait::Link(1));
    assert_eq!(driver.out.loads[3].granted, 7);
    for output in [12, 13, 0, 7, 14, 25, 25] {
        g.set_free_output(0, output);
        for (_, _, dirty) in &mut rows {
            *dirty = false;
        }
        driver.verify(&g, &rows, true);
    }
    rows[0] = (vec![load(7, 3, 0, 2, 7)], 1, true);
    driver.verify(&g, &rows, false);
    driver.verify(&g, &rows, true);
}

#[test]
fn changed_topology_invalidates_capacity_proofs_and_rejection_is_atomic() {
    let mut g = radial(vec![cable(0, 1, 7, 30), cable(2, 1, 7, 30)], 7, 0);
    let mut driver = Driver::default();
    g.set_free_output(0, 1_000);
    let mut rows = vec![(vec![load(0, 2, 7, 1, 10); 3], 2, false)];
    driver.verify(&g, &rows, true);
    let prior = driver.out.clone();
    let mut link = g.remove_cable(1).unwrap();
    assert_eq!(driver.update(&g, &rows, true), None);
    assert!(Arc::ptr_eq(&prior, &driver.out));
    link.capacity = 19;
    g.insert_cable(1, link).unwrap();
    driver.verify(&g, &rows, true);
    let prior = driver.out.clone();
    rows[0].2 = true;
    rows[0].0[1].demand = 3;
    assert_eq!(driver.update(&g, &rows, false), None);
    assert!(Arc::ptr_eq(&prior, &driver.out));
    rows[0].0[1].demand = 10;
    rows[0].0[2].port.tier = 0;
    assert_eq!(driver.update(&g, &rows, false), None);
    assert!(Arc::ptr_eq(&prior, &driver.out));
}

#[test]
fn mixed_supply_and_dirty_pages_match_reference_across_hundreds_of_epochs() {
    let mut seed = 1u64;
    let mut next = |range: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize % range
    };
    let mut driver = Driver::default();
    for tier in [0, 7] {
        let links = (1..=48)
            .map(|i| {
                cable(
                    i,
                    next(i),
                    tier,
                    if tier == 0 { next(61) as u64 } else { 10000 },
                )
            })
            .collect();
        let mut grid = radial(links, tier, 12);
        let mut rows = (0..9)
            .map(|_| {
                let loads = (0..30)
                    .map(|_| load(next(5), next(49), tier, 1, 7))
                    .collect();
                (loads, 10, true)
            })
            .collect::<Vec<Row>>();
        for epoch in 0..300 {
            let fixed = epoch % 7 != 0;
            grid.set_free_output(0, next(2010) as Power);
            for (loads, split, dirty) in &mut rows {
                *dirty = next(4) == 0;
                if !*dirty {
                    continue;
                }
                if !fixed {
                    if next(2) == 1 {
                        loads.push(load(next(4), next(49), tier, 1, 7));
                    } else {
                        loads.pop();
                    }
                }
                let n = next(loads.len() + 1);
                loads.rotate_left(n);
                *split = next(loads.len() + 1);
            }
            driver.verify(&grid, &rows, fixed);
        }
    }
}

#[test]
fn fixed_budget_delta_checks_counts_and_keeps_last_report_on_failure() {
    let mut g = radial(vec![cable(0, 1, 7, 100), cable(0, 2, 7, 100)], 7, 0);
    g.set_free_output(0, 20);
    let rows = [(vec![load(0, 1, 7, 1, 10), load(1, 2, 7, 1, 10)], 0, true)];
    let mut d = Driver::default();
    d.verify(&g, &rows, true);
    let first = d.out.clone();
    g.set_free_output(0, 10);
    assert_eq!(
        d.grid.redistribute(&g, &mut d.out, |n, submit| {
            assert_eq!(n, 1);
            submit(2, -1);
        }),
        Some(1)
    );
    assert_eq!(d.out.link_used, [10, 0]);
    assert_eq!(first.link_used, [10, 10]);
    assert_eq!(d.grid.touched(), 1);
    let old = d.out.clone();
    assert_eq!(
        d.grid.redistribute(&g, &mut d.out, |_, submit| {
            submit(1, -1);
            submit(2, 1);
        }),
        Some(1)
    );
    assert_eq!(d.out.link_used, [0, 10]);
    assert_eq!(old.link_used, [10, 0]);
    assert_eq!(d.grid.touched(), 2);
    for node in [1, 2, 99] {
        let prev = d.out.clone();
        assert!(d
            .grid
            .redistribute(&g, &mut d.out, |_, submit| submit(node, -1))
            .is_none());
        assert!(Arc::ptr_eq(&prev, &d.out));
        d.verify(&g, &rows, false);
    }
}
