//! 验收器要能抓出故意算错的分配。
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;
use mw_power_opt::*;

/// 什么都不供、把每个负载都报成“线路堵住”。
fn starve(i: &AllocInput) -> Detailed {
    let mut d = check(i, Options::default());
    let a = &mut d.allocation;
    for r in &mut a.loads {
        (r.granted, r.wait) = (0, Wait::Link(0));
    }
    for flow in [&mut a.source_out, &mut a.store_out, &mut a.store_in] {
        flow.fill(0);
    }
    a.link_used.fill(0);
    d.link_flow.fill(0);
    d
}

#[test]
fn rejecting_a_batch_that_fits_is_caught() {
    // 20 要走两条 10 的路才供得上，单看任何一条都不够。
    let g = Grid::new(GridSpec {
        nodes: 3,
        links: vec![cable(0, 1, 10), cable(0, 2, 10), cable(2, 1, 10)],
        sources: vec![free(0, 1, 30)],
        stores: vec![],
    });
    let loads = [load(1, 1, 20)];
    let i = input(&g, &loads);
    assert_eq!(
        check_allocation(&i, &starve(&i)),
        Err(Violation::PartialBatch(1))
    );
}

#[test]
fn rejecting_a_batch_that_does_not_fit_passes() {
    let g = Grid::new(GridSpec {
        nodes: 2,
        links: vec![cable(0, 1, 10)],
        sources: vec![free(0, 1, 30)],
        stores: vec![],
    });
    let loads = [load(1, 1, 20)];
    let i = input(&g, &loads);
    assert_eq!(check_allocation(&i, &starve(&i)), Ok(()));
}

#[test]
fn backward_flow_through_a_diode_is_neither_made_nor_accepted() {
    let g = Grid::new(GridSpec {
        nodes: 2,
        links: vec![Link {
            a: 1,
            b: 0,
            kind: LinkKind::Diode,
            capacity: 10,
        }],
        sources: vec![free(0, 1, 30)],
        stores: vec![],
    });
    let loads = [load(1, 1, 5)];
    let i = input(&g, &loads);
    let mut d = check(&i, Options::default());
    assert_eq!(d.allocation.loads[0].granted, 0);
    let a = &mut d.allocation;
    (a.loads[0].granted, a.loads[0].wait) = (5, Wait::None);
    (a.source_out[0], a.link_used[0], d.link_flow[0]) = (5, 5, -5);
    assert_eq!(
        check_allocation(&i, &d),
        Err(Violation::LinkOverCapacity(0))
    );
}

#[test]
fn random_grids_with_diodes_match_the_reference_grants() {
    let mut seed = 1u64;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 24) % n
    };
    for round in 0..2000 {
        let n = 3 + next(4) as usize;
        let mut spec = GridSpec {
            nodes: n,
            ..GridSpec::default()
        };
        for b in 1..n {
            for _ in 0..1 + next(2) {
                let (mut a, mut to) = (next(b as u64) as usize, b);
                if next(2) == 0 {
                    (a, to) = (to, a);
                }
                let mut link = cable(a, to, 1 + next(30));
                if next(2) == 0 {
                    link.kind = LinkKind::Diode;
                }
                spec.links.push(link);
            }
        }
        for _ in 0..2 {
            let at = next(n as u64) as usize;
            spec.sources.push(free(at, next(3) as u8, next(60)));
        }
        let at = next(n as u64) as usize;
        spec.stores.push(store(at, ChargeMode::Any));
        let mut g = Grid::new(spec);
        g.set_stored(0, next(40));
        let loads: Vec<_> = (0..5)
            .map(|j| load(j, next(n as u64) as usize, 1 + next(25)))
            .collect();
        let i = input(&g, &loads);
        let reference = FlowAllocator.allocate(&i);
        let actual = check(&i, Options::default()).allocation;
        assert_eq!(grants(&actual), grants(&reference), "round {round}");
    }
}
