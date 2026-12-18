mod common;
use common::*;
use mw_power::*;
use mw_power_opt::*;

fn grid(cap: Power) -> Grid {
    Grid::new(GridSpec {
        nodes: 2,
        sources: vec![free(0, 1, cap)],
        links: vec![cable(0, 1, 100)],
        stores: vec![],
    })
}

#[test]
fn exact_peers_strict_classes_and_fallback() {
    let g = grid(80);
    let mut l = [load(0, 1, 60), load(1, 1, 40), load(2, 1, 40)];
    let i = input(&g, &l);
    assert_eq!(grants(&compare(&i)), [60, 0, 0]);
    let a = check(&i, peers(3)).allocation;
    assert_eq!(grants(&a), [0, 40, 40]);
    assert_eq!(a.source_out, [80]);
    assert_eq!(a.loads[0].wait, Wait::SourceShort);
    let mut opts = peers(3);
    opts.exact_limit = 2;
    assert_eq!(grants(&check(&i, opts.clone()).allocation), [60, 0, 0]);
    opts.hint.granted = vec![2];
    assert_eq!(grants(&check(&i, opts).allocation), [0, 40, 40]);
    l[0].demand = 50;
    let opts = Options {
        classes: Some(LoadClass(vec![0, 1, 1])),
        ..Options::default()
    };
    assert_eq!(grants(&check(&input(&g, &l), opts).allocation), [50, 0, 0]);
    assert_eq!(
        grants(&check(&input(&g, &l[1..]), peers(2)).allocation),
        [40, 40]
    );
}

#[test]
fn level_priority_and_odd_remainder() {
    let g = Grid::new(GridSpec {
        nodes: 3,
        sources: vec![free(0, 1, 50), free(1, 1, 50)],
        links: vec![cable(0, 2, 100), cable(1, 2, 100)],
        stores: vec![],
    });
    let loads = [load(0, 2, 80)];
    let i = input(&g, &loads);
    assert_eq!(compare(&i).source_out, [50, 30]);
    let mut opts = Options {
        sharing: SupplySharing::Level,
        ..Options::default()
    };
    assert_eq!(check(&i, opts.clone()).allocation.source_out, [40, 40]);
    let loads = [load(0, 2, 81)];
    let i = input(&g, &loads);
    assert_eq!(check(&i, opts.clone()).allocation.source_out, [41, 40]);
    opts.hint.source_out = vec![40, 41];
    assert_eq!(check(&i, opts.clone()).allocation.source_out, [40, 41]);
    let mut spec = g.spec().clone();
    spec.sources = vec![free(0, 1, 30), free(1, 3, 30), free(2, 3, 30)];
    let g = Grid::new(spec);
    let loads = [load(0, 2, 70)];
    let i = input(&g, &loads);
    opts.hint.source_out.clear();
    assert_eq!(compare(&i).source_out, [30, 30, 10]);
    assert_eq!(check(&i, opts).allocation.source_out, [30, 20, 20]);
}

#[test]
fn cut_and_parallel_cables() {
    let mut spec = grid(100).spec().clone();
    spec.links[0].capacity = 60;
    let loads = [load(0, 1, 40), load(1, 1, 40)];
    let g = Grid::new(spec.clone());
    let a = compare(&input(&g, &loads));
    assert_eq!(a.loads[1].wait, Wait::Link(0));
    assert_eq!(a.link_used, [40]);
    spec.links.push(cable(0, 1, 60));
    let g = Grid::new(spec);
    let a = compare(&input(&g, &loads));
    assert_eq!(a.link_used.iter().sum::<u64>(), 80);
    assert_eq!(grants(&a), [40, 40]);
}

#[test]
fn reverse_residual_and_transit() {
    let g = Grid::new(GridSpec {
        nodes: 4,
        sources: vec![free(0, 1, 10), free(1, 2, 10)],
        links: vec![cable(0, 2, 100), cable(1, 2, 100), cable(0, 3, 100)],
        stores: vec![],
    });
    let a = compare(&input(&g, &[load(0, 2, 10), load(1, 3, 10)]));
    assert_eq!(grants(&a), [10, 10]);
    assert_eq!(a.source_out, [10, 10]);
    assert_eq!(a.link_used, [0, 10, 10]);
}

#[test]
fn charging_respects_source_kind_and_discharge_is_not_supply_for_charge() {
    for (mode, n) in [(ChargeMode::FreeOnly, 0), (ChargeMode::Any, 5)] {
        let mut spec = grid(30).spec().clone();
        spec.sources[0].kind = SourceKind::Fuel;
        spec.stores.push(store(1, mode));
        let g = Grid::new(spec);
        let a = compare(&input(&g, &[load(0, 1, 25)]));
        assert_eq!(a.store_in, [n]);
        assert_eq!(a.source_out, [25 + n]);
    }
    let mut spec = grid(0).spec().clone();
    spec.stores = vec![store(0, ChargeMode::Any), store(1, ChargeMode::Any)];
    let mut g = Grid::new(spec);
    g.set_stored(0, 100);
    assert_eq!(compare(&input(&g, &[])).store_in, [0, 0]);
}

#[test]
fn load_hint_uses_ids_and_repeated_power_is_stable() {
    let g = grid(30);
    let loads = [load(11, 1, 30), load(42, 1, 30)];
    let i = input(&g, &loads);
    let mut opts = peers(2);
    assert_eq!(grants(&check(&i, opts.clone()).allocation), [30, 0]);
    opts.hint.granted = vec![42];
    let got = check(&i, opts.clone());
    assert_eq!(grants(&got.allocation), [0, 30]);
    for _ in 0..100 {
        assert_eq!(check(&i, opts.clone()), got)
    }
}

#[test]
fn port_status_zero_and_no_path() {
    let mut spec = grid(90).spec().clone();
    spec.links.push(Link {
        a: 1,
        b: 2,
        kind: LinkKind::Cable { rated_tier: 0 },
        capacity: 60,
    });
    spec.nodes = 3;
    let g = Grid::new(spec);
    let mut loads = [
        load(0, 1, 30),
        load(1, 1, 1),
        load(2, 1, 0),
        load(3, 2, 1),
        load(4, 1, 1),
    ];
    loads[0].port.width = 1;
    loads[1].port = loads[0].port;
    loads[4].min_tier = 2;
    let got = compare(&input(&g, &loads));
    assert_eq!(got.loads[1].wait, Wait::PortLimit);
    assert_eq!(got.loads[2].wait, Wait::None);
    assert_eq!(got.loads[3].wait, Wait::NoPath);
    assert_eq!(got.loads[4].wait, Wait::Status(TermStatus::TierTooLow));
}

#[test]
fn fallback_on_invalid_options_and_input_is_total() {
    let g = grid(30);
    let loads = [load(0, 1, 20), load(1, 1, 10)];
    let mut i = input(&g, &loads);
    let mut opt = OptAllocator::new(Options {
        classes: Some(LoadClass(vec![1, 0])),
        ..Options::default()
    });
    assert_eq!(opt.solve(&i), Err(OptError::ClassOrder));
    assert_eq!(opt.allocate(&i), compare(&i));
    opt.opts.classes = None;
    opt.opts.hint.source_out = vec![1, 2];
    assert_eq!(opt.solve(&i), Err(OptError::HintLength));
    opt.opts.hint.source_out.clear();
    i.source_avail.clear();
    assert_eq!(opt.solve(&i), Err(OptError::BadIndex));
    assert_eq!(grants(&opt.allocate(&i)), [0, 0]);
}

#[test]
fn settlement_is_independent_of_external_observations() {
    let settle = |step: u64| {
        let mut spec = grid(30).spec().clone();
        spec.sources[0].kind = SourceKind::Fuel;
        spec.stores.push(store(1, ChargeMode::Any));
        let mut g = Grid::new(spec);
        g.add_fuel(0, 120_000);
        g.set_stored(0, 70_000);
        let mut remain = 10_000;
        while remain != 0 {
            let a = g.allocate(&OptAllocator::default(), &[load(0, 1, 25)]);
            let dt = step
                .min(remain)
                .min(g.next_event_ms(&a).unwrap_or(u64::MAX));
            g.advance(&a, dt);
            remain -= dt;
        }
        (g.fuel(0), g.stored(0))
    };
    assert_eq!(settle(10000), settle(2000));
    assert_eq!(settle(10000), settle(1));
}
