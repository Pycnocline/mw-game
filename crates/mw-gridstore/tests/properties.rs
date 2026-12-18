use mw_gridstore::*;

struct Dice(u64);
impl Dice {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 24) % 10_000 % n
    }
}
fn schedule(seed: u64, kind: u8, total: u64, mut f: impl FnMut(u64, bool)) {
    let mut rng = Dice(seed);
    let save = rng.next(total);
    let mut time = 0;
    while time < total {
        let dt = match kind {
            0 => total,
            1 => 1,
            _ => 1 + rng.next(40),
        }
        .min(total - time);
        f(dt, (time..time + dt).contains(&save) && kind == 2);
        time += dt;
    }
}

#[test]
fn five_hundred_sequences_preserve_stock_and_canonical_saves() {
    for seed in 0..500 {
        let mut r = Dice(seed);
        let mut c = Cabinet::new(CABINETS[r.next(3) as usize]);
        c.set_stored_mu(r.next(10000));
        let mut a = Array::new(7);
        for _ in 0..1 + r.next(5) {
            a.add_unit(r.next(3) as usize).unwrap()
        }
        a.add_port(3, 2).unwrap();
        a.set_stored_mu(if seed % 3 == 0 {
            a.capacity_mu() - r.next(10000)
        } else {
            r.next(10000)
        });
        let mut pump = Station::new(1 + r.next(4), 1 + r.next(5) as u32, HeadPolicy::Recompute);
        if seed % 2 == 0 {
            assert!(pump.set_units(&[PUMP_T2, PUMP_T4, TURBINE_T2, TURBINE_T4]))
        }
        pump.set_water(r.next(5));
        let input = r.next(1000);
        let output = r.next(1000);
        let turbine = if seed % 3 == 0 { 0 } else { output };
        let total = r.next(700) + 1;
        let run = |kind| {
            let (mut c, mut a, mut pump) = (c.clone(), a.clone(), pump.clone());
            let start = pump.stored_mu();
            let mut changes = [0u64; 7];
            let mut delta = 0;
            schedule(seed, kind, total, |dt, restore| {
                let before = a.stored_mu();
                let f = a.advance(dt, input, output);
                assert_eq!(
                    before + f.charged_mu,
                    a.stored_mu() + f.discharged_mu + f.leaked_mu
                );
                assert!(a.stored_mu() <= a.capacity_mu());
                let q = pump.advance(dt, input, turbine);
                assert!(pump.stored_units() <= pump.max_units());
                delta += q.stored_delta_mu;
                let transfer = c.transfer(dt, input * dt, turbine == 0);
                for (x, n) in changes.iter_mut().zip([
                    f.charged_mu,
                    f.discharged_mu,
                    f.leaked_mu,
                    f.passed_through_mu,
                    q.drawn_mu,
                    q.delivered_mu,
                    transfer,
                ]) {
                    *x += n
                }
                if restore {
                    a = Array::decode(&a.encode()).unwrap();
                    pump = Station::decode(&pump.encode()).unwrap();
                    c = Cabinet::decode(&c.encode()).unwrap();
                }
            });
            assert_eq!(delta, pump.stored_mu() as i64 - start as i64);
            (a.encode(), pump.encode(), c.encode(), changes)
        };
        let reference = run(0);
        assert_eq!(run(1), reference, "seed {seed}");
        assert_eq!(run(2), reference);
    }
}

#[test]
fn subsecond_eviction_matches_each_millisecond_across_saves() {
    let mut m = Meter::new();
    let mut reference = Vec::new();
    for seed in 0..500 {
        let mut rng = Dice(seed);
        let power = rng.next(10_000);
        let total = 1 + rng.next(1700);
        let mut once = m.clone();
        once.record(total, power);
        let mut segmented = m.clone();
        schedule(seed, 2, total, |dt, restore| {
            segmented.record(dt, power);
            if restore {
                segmented = Meter::decode(&segmented.encode()).unwrap()
            }
        });
        for _ in 0..total {
            m.record(1, power);
            reference.push(power);
        }
        assert_eq!(m.encode(), once.encode());
        assert_eq!(m.encode(), segmented.encode());
        let tail = reference.len().saturating_sub(10_000);
        assert_eq!(m.stat.total_mu(Window::S10), reference[tail..].iter().sum());
    }
    let mut once = m.clone();
    once.record(3_601_111, 77);
    for _ in 0..3_601_111 {
        m.record(1, 77)
    }
    assert_eq!(m.encode(), once.encode());
    assert_eq!(m.stat.total_mu(Window::H1), 3_600_000 * 77);
}

#[test]
fn random_switch_and_whole_batch_bus_invariants() {
    let mut rng = Dice(45);
    let mut s = Switch::new(700, 300);
    for _ in 0..500 {
        let reading = rng.next(1000) as i64;
        let prev = s.on();
        let now = s.update(reading);
        if !now && prev {
            assert!(reading <= 300)
        }
        if now && !prev {
            assert!(reading >= 700)
        }
        s = Switch::decode(&s.encode()).unwrap();
        let (a, b, bus) = (rng.next(5000), rng.next(5000), rng.next(5000));
        let loads: Vec<_> = (0..10).map(|_| rng.next(900)).collect();
        let v = bus_flow(a, b, bus, &loads);
        assert!(v.bus_used <= a.min(b).min(bus));
        assert_eq!(v.bus_used, v.granted.iter().sum());
        for (grant, demand) in v.granted.iter().zip(loads) {
            assert!(*grant == 0 || *grant == demand)
        }
    }
}

fn damaged<T>(bytes: Vec<u8>, decode: impl Fn(&[u8]) -> Result<T, DecodeError>) {
    for end in 0..bytes.len() {
        assert!(decode(&bytes[..end]).is_err())
    }
    let mut corrupt = bytes.clone();
    corrupt[0] = 255;
    assert!(decode(&corrupt).is_err());
    let mut extra = bytes;
    extra.push(0);
    assert!(decode(&extra).is_err());
}
#[test]
fn damaged_versions_truncation_and_misaligned_buckets_fail() {
    damaged(Cabinet::new(CABINETS[0]).encode(), Cabinet::decode);
    damaged(
        Cell {
            capacity_units: CELLS[0],
            stored_mu: 1,
        }
        .encode(),
        Cell::decode,
    );
    damaged(Array::new(7).encode(), Array::decode);
    damaged(
        Station::new(20, 4, HeadPolicy::BookKeep).encode(),
        Station::decode,
    );
    damaged(Switch::new(40, -20).encode(), Switch::decode);
    let mut m = Meter::new();
    m.record(1500, 12);
    damaged(m.encode(), Meter::decode);
    damaged(m.stat.encode(), Stat::decode);
    let mut bad = m.stat.encode();
    bad[10] ^= 1;
    assert_eq!(Stat::decode(&bad), Err(DecodeError::Invalid));
    let mut bad = m.stat.encode();
    bad[34] ^= 1;
    assert_eq!(Stat::decode(&bad), Err(DecodeError::Invalid));
}
