mod common;
use common::*;
use mw_power::*;
use mw_power_opt::*;

struct Dice(u64);
impl Dice {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((self.0 >> 24) % 10_000) as usize % n
    }
}

#[test]
fn two_thousand_grids_match_reservations_and_never_waste_more_cable() {
    let mut better = 0;
    for seed in 0..2000 {
        let mut r = Dice(seed);
        let n = 4 + r.next(4);
        let mut spec = GridSpec {
            nodes: n,
            ..GridSpec::default()
        };
        for a in 0..n {
            for b in a + 1..n {
                if r.next(3) != 0 {
                    spec.links.push(cable(a, b, r.next(40) as u64))
                }
            }
        }
        for _ in 0..3 {
            let mut s = free(r.next(n), r.next(3) as u8, r.next(40) as u64);
            if r.next(2) == 0 {
                s.kind = SourceKind::Fuel
            }
            spec.sources.push(s);
        }
        spec.stores.push(store(r.next(n), ChargeMode::Any));
        spec.stores.push(store(r.next(n), ChargeMode::FreeOnly));
        let mut g = Grid::new(spec);
        for k in 0..2 {
            g.set_stored(k, r.next(20) as u64)
        }
        let loads: Vec<_> = (0..5)
            .map(|j| load(j, r.next(n), r.next(45) as u64))
            .collect();
        let i = input(&g, &loads);
        let strict = compare(&i);
        let opts = Options {
            classes: Some(LoadClass(vec![0, 1, 1, 1, 1])),
            sharing: SupplySharing::Level,
            ..Options::default()
        };
        let actual = check(&i, opts.clone()).allocation;
        assert_eq!(actual.loads[0].granted, strict.loads[0].granted);
        let total = |a: &Allocation| grants(a).iter().sum::<u64>();
        assert!(total(&actual) >= total(&strict), "seed {seed}");
        better += usize::from(total(&actual) > total(&strict));
        let mut prior = opts.clone();
        prior.hint = Hint {
            source_out: actual.source_out.clone(),
            granted: actual
                .loads
                .iter()
                .filter(|x| x.granted > 0)
                .map(|x| x.id)
                .collect(),
        };
        let jitter = |a: Allocation| {
            let flips = a
                .loads
                .iter()
                .zip(&actual.loads)
                .filter(|(x, y)| x.granted != y.granted)
                .count() as u64;
            flips
                + a.source_out
                    .iter()
                    .zip(&actual.source_out)
                    .map(|(x, y)| x.abs_diff(*y))
                    .sum::<u64>()
        };
        assert_eq!(jitter(check(&i, prior.clone()).allocation), 0);
        let mut changed = loads.clone();
        changed[r.next(5)].demand += 1;
        let next = input(&g, &changed);
        assert!(
            jitter(check(&next, prior).allocation) <= jitter(check(&next, opts.clone()).allocation)
        );
        let mut reversed = loads;
        reversed[1..].reverse();
        assert_eq!(
            total(&check(&input(&g, &reversed), opts).allocation),
            total(&actual)
        );
    }
    assert!(better > 0);
}

// Enumerate every subset of requests and every signed integer cable flow,
// independently of the search algorithm. For fixed demand and flows the
// required generation at each vertex follows directly from conservation.
#[test]
fn peer_maximum_level_vector_and_cost_are_exhaustive_optima() {
    let mut r = Dice(813);
    for _ in 0..256 {
        let specs: [i32; 3] = std::array::from_fn(|_| r.next(4) as i32);
        let caps: [i32; 3] = std::array::from_fn(|_| r.next(4) as i32);
        let needs: [i32; 3] = std::array::from_fn(|_| r.next(4) as i32 + 1);
        let g = Grid::new(GridSpec {
            nodes: 3,
            sources: (0..3).map(|k| free(k, 1, specs[k] as u64)).collect(),
            links: (0..3)
                .map(|k| cable(k, (k + 1) % 3, caps[k] as u64))
                .collect(),
            stores: vec![],
        });
        let loads: Vec<_> = (0..3).map(|k| load(k, k, needs[k] as u64)).collect();
        let i = input(&g, &loads);
        let a = check(
            &i,
            Options {
                sharing: SupplySharing::Level,
                ..peers(3)
            },
        )
        .allocation;
        let mut best = None;
        let mut best_grants = [0; 3];
        let mut best_out = [0; 3];
        let mut best_cost = 0;
        for mask in 0..8u32 {
            let d: [i32; 3] =
                std::array::from_fn(|j| if mask & (4 >> j) != 0 { needs[j] } else { 0 });
            let class = (d.iter().sum::<i32>(), mask.count_ones(), mask);
            for x in -caps[0]..=caps[0] {
                for y in -caps[1]..=caps[1] {
                    for z in -caps[2]..=caps[2] {
                        let out = [d[0] + x - z, d[1] + y - x, d[2] + z - y];
                        if (0..3).any(|v| !(0..=specs[v]).contains(&out[v])) {
                            continue;
                        }
                        let mut desc = out;
                        desc.sort_unstable_by(|a, b| b.cmp(a));
                        let cost = x.abs() + y.abs() + z.abs();
                        let score = (class, std::cmp::Reverse(desc), out, -cost);
                        if best.is_none_or(|prev| prev < score) {
                            best = Some(score);
                            best_grants = d;
                            best_out = out;
                            best_cost = cost;
                        }
                    }
                }
            }
        }
        assert_eq!(grants(&a), best_grants.map(|v| v as u64));
        assert_eq!(a.source_out, best_out.map(|v| v as u64));
        assert_eq!(a.link_used.iter().sum::<u64>(), best_cost as u64);
    }
}

#[test]
fn checker_rejects_forged_meters_and_circulation() {
    let g = Grid::new(GridSpec {
        nodes: 3,
        sources: vec![free(0, 1, 30)],
        stores: vec![],
        links: vec![cable(0, 1, 40), cable(1, 2, 40), cable(2, 0, 40)],
    });
    let loads = [load(0, 1, 10)];
    let i = input(&g, &loads);
    let mut d = check(&i, Options::default());
    d.link_flow[0] += 1;
    assert_eq!(
        check_allocation(&i, &d),
        Err(Violation::LinkOverCapacity(0))
    );
    d.allocation.link_used[0] += 1;
    assert_eq!(check_allocation(&i, &d), Err(Violation::NodeNotBalanced(0)));
    d.allocation.link_used[1..].fill(1);
    d.link_flow[1..].fill(1);
    assert_eq!(check_allocation(&i, &d), Err(Violation::CircularFlow));
}

#[test]
fn one_changed_demand_does_not_increase_switching_cost() {
    let g = Grid::new(GridSpec {
        nodes: 2,
        sources: vec![free(0, 1, 30), free(1, 1, 30)],
        stores: vec![],
        links: vec![cable(0, 1, 100)],
    });
    let mut opts = Options {
        sharing: SupplySharing::Level,
        ..peers(3)
    };
    let mut loads = [load(1, 1, 20), load(2, 1, 30), load(3, 1, 30)];
    let before = check(&input(&g, &loads), opts.clone()).allocation;
    opts.hint = Hint {
        granted: vec![2, 3],
        source_out: before.source_out.clone(),
    };
    assert_eq!(check(&input(&g, &loads), opts.clone()).allocation, before);
    loads[0].demand = 30;
    let i = input(&g, &loads);
    let jitter = |a: Allocation| {
        let changed = a
            .loads
            .iter()
            .zip(&before.loads)
            .filter(|(x, y)| x.granted != y.granted)
            .count() as u64;
        changed
            + a.source_out
                .iter()
                .zip(&before.source_out)
                .map(|(x, y)| x.abs_diff(*y))
                .sum::<u64>()
    };
    let hinted = check(&i, opts.clone()).allocation;
    opts.hint = Hint::default();
    assert!(jitter(hinted) < jitter(check(&i, opts).allocation));
}

#[test]
#[ignore = "release timing probe, use --ignored --nocapture"]
fn large_grid() {
    let n = 2000;
    let mut spec = GridSpec {
        nodes: n,
        ..Default::default()
    };
    for v in 0..n {
        spec.links.push(cable(v, (v + 1) % n, 100));
        spec.links.push(cable(v, (v + 157) % n, 100));
    }
    for v in (0..n).step_by(100) {
        spec.sources.push(free(v, 1, 100))
    }
    let loads: Vec<_> = (0..300).map(|j| load(j, (j * 23) % n, 5)).collect();
    let g = Grid::new(spec);
    let i = input(&g, &loads);
    let timer = std::time::Instant::now();
    let a = OptAllocator::default().allocate(&i);
    eprintln!(
        "2000 nodes, 4000 links, 300 loads, elapsed {:?}",
        timer.elapsed()
    );
    assert_eq!(grants(&a), vec![5; 300]);
}

#[test]
fn previous_draw_includes_charging_and_does_not_move_the_odd_unit() {
    let mut spec = GridSpec {
        nodes: 2,
        sources: vec![free(0, 1, 30), free(1, 1, 30)],
        stores: vec![store(1, ChargeMode::FreeOnly)],
        links: vec![cable(0, 1, 50)],
    };
    spec.sources[0].kind = SourceKind::Fuel;
    spec.stores[0].capacity = 2;
    let g = Grid::new(spec);
    let loads = [load(12, 0, 1)];
    let i = input(&g, &loads);
    let mut opts = Options {
        sharing: SupplySharing::Level,
        ..Options::default()
    };
    let d = check(&i, opts.clone());
    assert_eq!(d.allocation.source_out, [1, 2]);
    opts.hint = Hint {
        granted: vec![12],
        source_out: vec![1, 2],
    };
    assert_eq!(check(&i, opts), d);
}
