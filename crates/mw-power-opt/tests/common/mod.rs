use mw_power::*;
use mw_power_opt::*;

pub fn cable(a: usize, b: usize, capacity: Power) -> Link {
    Link {
        a,
        b,
        kind: LinkKind::Cable { rated_tier: 1 },
        capacity,
    }
}

pub fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        seq,
        tier: 1,
        width: 4,
    }
}

pub fn free(node: usize, priority: u8, max_output: Power) -> Source {
    Source {
        port: port(node, node as u32),
        priority,
        kind: SourceKind::Free,
        max_output,
    }
}

pub fn store(node: usize, charge: ChargeMode) -> Store {
    Store {
        port: port(node, 20),
        priority: 2,
        charge,
        capacity: 100_000,
        leak: 0,
        shared: None,
    }
}

pub fn load(id: usize, node: usize, demand: Power) -> LoadReq {
    LoadReq {
        id,
        port: port(node, id as u32),
        min_tier: 1,
        demand,
    }
}

pub fn input<'a>(grid: &'a Grid, loads: &'a [LoadReq]) -> AllocInput<'a> {
    let spec = grid.spec();
    AllocInput {
        spec,
        topo: grid.topology(),
        loads,
        source_avail: spec.sources.iter().map(|s| s.max_output).collect(),
        store_avail: spec
            .stores
            .iter()
            .enumerate()
            .map(|(j, _)| grid.stored(j))
            .collect(),
        store_room: spec
            .stores
            .iter()
            .enumerate()
            .map(|(j, s)| s.capacity - grid.stored(j))
            .collect(),
    }
}

pub fn check(i: &AllocInput, opts: Options) -> Detailed {
    let got = OptAllocator::new(opts).solve(i).unwrap();
    check_allocation(i, &got).unwrap();
    got
}

pub fn grants(a: &Allocation) -> Vec<u64> {
    a.loads.iter().map(|r| r.granted).collect()
}

pub fn peers(n: usize) -> Options {
    Options {
        classes: Some(LoadClass(vec![0; n])),
        ..Options::default()
    }
}

pub fn compare(i: &AllocInput) -> Allocation {
    let reference = FlowAllocator.allocate(i);
    let actual = check(i, Options::default()).allocation;
    assert_eq!(grants(&actual), grants(&reference));
    assert_eq!(actual.source_out, reference.source_out);
    assert_eq!(actual.store_out, reference.store_out);
    assert_eq!(actual.store_in, reference.store_in);
    assert!(actual.link_used.iter().sum::<u64>() <= reference.link_used.iter().sum());
    actual
}
