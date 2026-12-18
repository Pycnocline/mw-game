use mw_pathfind::*;

#[test]
fn reservations_supply_and_receivers() {
    let p1 = Source {
        id: 1,
        cost: 3000,
        have: 20,
        reserve: 0,
        committed: 0,
    };
    let mut p2 = Source {
        id: 2,
        cost: 2000,
        have: 50,
        reserve: 0,
        committed: 0,
    };
    assert_eq!(plan_supply(30, &[p1, p2]), [(2, 30)]);
    p2.reserve = 40;
    assert_eq!(plan_supply(30, &[p1, p2]), [(2, 10), (1, 20)]);
    p2.committed = 5;
    assert_eq!(plan_supply(30, &[p1, p2]), [(2, 5), (1, 20)]);
    assert_eq!(maintain_request(20, 12, 5), 3);
    assert_eq!(sink_room(8, 4), 4);
    let a = Sink {
        id: 2,
        priority: 30,
        cost: 100,
        room: 8,
        in_flight: 4,
    };
    let b = Sink {
        id: 1,
        priority: 10,
        cost: 50,
        room: 10,
        in_flight: 0,
    };
    assert_eq!(choose_sink(&[a, b], 4), Some(2));
    assert_eq!(choose_sink(&[a, b], 5), Some(1));
    assert_eq!(choose_sink(&[a, b], 11), None);
    for n in 0..1000 {
        let sources: Vec<_> = (0..8)
            .map(|j| Source {
                id: j,
                cost: u64::from(j * n % 7),
                have: (n + j * 31) % 200,
                reserve: j * 7,
                committed: n % 30,
            })
            .collect();
        let free = |s: &Source| s.have.saturating_sub(s.reserve).saturating_sub(s.committed);
        let plan = plan_supply(n, &sources);
        assert_eq!(plan, plan_supply(n, &sources));
        assert_eq!(
            plan.iter().map(|p| p.1).sum::<u32>(),
            n.min(sources.iter().map(free).sum())
        );
        for (id, count) in plan {
            assert!(count > 0 && count <= free(&sources[id as usize]))
        }
    }
}

#[test]
fn rotor_fairness_and_failure_do_not_consume_turns() {
    let mut r = Rotor { next: usize::MAX };
    assert_eq!(r.pick(0, &|_| true), None);
    for len in 1..=8 {
        for mask in 0..(1 << len) {
            let before = r;
            let chosen = r.pick(len, &|j| mask & (1 << j) != 0);
            if mask == 0 {
                assert_eq!(r, before);
                assert!(chosen.is_none())
            } else {
                assert_eq!(r.next, (chosen.unwrap() + 1) % len)
            }
            let mut counts = vec![0; len];
            for _ in 0..20 * len {
                counts[r.pick(len, &|_| true).unwrap()] += 1
            }
            assert_eq!(counts, vec![20; len]);
            assert_eq!(Rotor::decode(&r.encode()), r);
        }
    }
}

#[test]
fn aligned_quotas_survive_replacement_and_reload() {
    let mut f = Fanout::new(3, ITEM_QUOTA);
    let mut counts = [0; 3];
    for _ in 0..10 {
        counts[f.offer(0, &|_| true).unwrap()] += 1
    }
    assert_eq!(counts, [4, 3, 3]);
    let mut copy = f.clone();
    assert_eq!(copy.offer(1, &|_| true), Some(1));
    assert_eq!(f.offer(1, &|i| i != 1), Some(2));
    let mut f = Fanout::new(1, ITEM_QUOTA);
    for _ in 0..32 {
        assert_eq!(f.offer(900, &|_| true), Some(0))
    }
    f.set_exit_empty(0);
    f.replace_exit(0);
    assert_eq!(f.offer(999, &|_| true), None);
    let bytes = f.encode();
    for n in 0..bytes.len() {
        assert!(Fanout::decode(&bytes[..n]).is_err())
    }
    let mut f = Fanout::decode(&bytes).unwrap();
    assert_eq!(f.offer(1000, &|_| true), Some(0));
    assert_eq!(f.offer(999, &|_| true), None);
}
#[test]
fn every_exit_usage_is_bounded_and_saved_progress_agrees() {
    let mut f = Fanout::new(8, 7);
    let mut copy = f.clone();
    let mut counters = std::collections::BTreeMap::new();
    let mut t = 0;
    let mut seed = 371u64;
    for _ in 0..10_000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        t += (seed >> 24) % 19;
        let available = |j: usize| seed & (1 << j) != 0;
        let selected = f.offer(t, &available);
        assert_eq!(copy.offer(t, &available), selected);
        if let Some(i) = selected {
            let usage = counters.entry((t / WINDOW_MS, i)).or_insert(0);
            *usage += 1;
            assert!(*usage <= 7)
        }
        if seed % 3 == 0 {
            copy = Fanout::decode(&copy.encode()).unwrap()
        }
    }
}
#[test]
fn binding_checks_and_recovery_find_directed_cycles() {
    let mut g = TunnelGraph::new();
    for id in 0..14 {
        g.add_node(id)
    }
    g.bind(0, 1).unwrap();
    g.bind(1, 2).unwrap();
    assert_eq!(g.can_bind(2, 0), Err(BindError::Cycle(vec![0, 1, 2])));
    assert!(g.find_cycles().is_empty());
    assert_eq!(g.can_bind(1, 1), Err(BindError::Cycle(vec![1])));
    assert_eq!(g.can_bind(1, 100), Err(BindError::Unknown));
    g.restore_edge(1, 0).unwrap();
    assert_eq!(g.find_cycles(), [vec![0, 1]]);
    g.restore_edge(2, 0).unwrap();
    g.restore_edge(2, 1).unwrap();
    assert_eq!(g.find_cycles(), [vec![0, 1], vec![0, 1, 2], vec![1, 2]]);
    g.unbind(1, 0);
    g.unbind(2, 0);
    g.unbind(2, 1);
    assert!(g.find_cycles().is_empty());
    for i in 4..12 {
        g.bind(3, i).unwrap()
    }
    assert_eq!(g.bind(3, 12), Err(BindError::TooManyExits));
}
