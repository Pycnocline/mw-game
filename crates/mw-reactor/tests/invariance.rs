use mw_reactor::{enriched::*, fission::*, fusion::*};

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
    let checkpoint = rng.next(total);
    let mut time = 0;
    while time < total {
        let dt = match kind {
            0 => total,
            1 => 1,
            _ => 1 + rng.next(40),
        }
        .min(total - time);
        f(dt, (time..time + dt).contains(&checkpoint) && kind == 2);
        time += dt;
    }
}

#[test]
fn five_hundred_layouts_preserve_heat_events_fuel_and_energy() {
    for seed in 0..500 {
        let mut rng = Dice(seed);
        let mut l = Layout::default();
        for v in l.cells.iter_mut().flatten() {
            *v = [Cell::Empty, Cell::Rod, Cell::Moderator, Cell::Sink][rng.next(4) as usize];
        }
        let live = l.live_rods();
        let before = rates(&l, &live, Mode::Full);
        for idx in 0..25 {
            if l.cells[idx / 5][idx % 5] != Cell::Empty {
                continue;
            }
            let mut cooled = l.clone();
            cooled.cells[idx / 5][idx % 5] = Cell::Sink;
            assert!(rates(&cooled, &live, Mode::Full).shell_heat_x24 <= before.shell_heat_x24);
        }
        let mut initial = Core::new(l);
        initial.advance(rng.next(10000) * 31);
        for (r, row) in live.iter().enumerate() {
            for (c, &v) in row.iter().enumerate() {
                if v && rng.next(4) == 0 {
                    initial.load_rod(r, c, 1 + rng.next(500))
                }
            }
        }
        let total = 1 + rng.next(500);
        let run = |kind| {
            let mut core = initial.clone();
            let mut energy = 0;
            let mut unused = 0;
            let mut events = Vec::new();
            schedule(seed, kind, total, |dt, restore| {
                let expected = if dt == 1 {
                    Some(core.shell_x24() + core.current_rates().shell_heat_x24)
                } else {
                    None
                };
                let s = core.advance(dt);
                if let Some(h) = expected {
                    assert_eq!(core.shell_x24(), h + s.discarded_cooling_x24 as i64);
                }
                energy += s.energy_mu;
                unused += s.discarded_cooling_x24;
                events.extend(s.events);
                if restore {
                    core = Core::decode(&core.encode()).unwrap()
                }
            });
            (core.encode(), energy, unused, events)
        };
        let expected = run(0);
        assert_eq!(run(1), expected);
        assert_eq!(run(2), expected);
    }
}

#[test]
fn five_hundred_burns_conserve_submicroliter_credits() {
    for seed in 0..500 {
        let mut rng = Dice(seed);
        let fuel = rng.next(4) as usize;
        let boost = rng.next(2) == 1;
        let mut initial = Reactor::new(fuel, boost);
        *initial.tanks_mut() = Tanks {
            fuel_ul: rng.next(1000),
            booster_ul: rng.next(100),
            coolant_ul: rng.next(5000),
            waste_room_ul: rng.next(1000),
        };
        let demand = rng.next(3000);
        let supply = 3 * rng.next(10000);
        let total = 1 + rng.next(1000);
        let run = |kind| {
            let mut reactor = initial.clone();
            let mut energy = 0;
            schedule(seed, kind, total, |dt, restore| {
                energy += reactor.advance(dt, demand, supply).energy_mu;
                if restore {
                    reactor = Reactor::decode(&reactor.encode()).unwrap()
                }
            });
            let used = initial.tanks().fuel_ul - reactor.tanks().fuel_ul;
            assert_eq!(
                used,
                initial.tanks().waste_room_ul - reactor.tanks().waste_room_ul
            );
            let v = FUELS[fuel].units_per_ml * if boost { 3 } else { 2 } / 2;
            assert_eq!(used * v, energy + reactor.fuel_credit_mu());
            (reactor.encode(), energy)
        };
        let expected = run(0);
        assert_eq!(run(1), expected);
        assert_eq!(run(2), expected);
    }
}

#[test]
fn five_hundred_ring_and_turbine_intervals_conserve_upkeep_and_batches() {
    for seed in 0..500 {
        let mut rng = Dice(seed);
        let generation = rng.next(3) as usize;
        let spec = RINGS[generation];
        let mut initial = Ring::new(
            generation,
            Recipe {
                in_a_ml: 1 + rng.next(20),
                in_b_ml: 1 + rng.next(20),
                time_ms: 1 + rng.next(100),
                plasma_ml: 1 + rng.next(20),
            },
        );
        let startup = spec.start_mu.div_ceil(spec.port_cap);
        initial.advance(startup + rng.next(401) - 200, spec.port_cap, 0, 0);
        let power = rng.next(10000) * 5;
        let total = 1 + rng.next(1000);
        let amounts = (rng.next(200), rng.next(250));
        let plasma = rng.next(70);
        let run = |kind| {
            let mut ring = initial.clone();
            let mut turbine = PLASMA_TURBINE;
            let (mut a, mut b) = amounts;
            let (mut stock, mut energy, mut intake, mut output) = (plasma, 0, 0, 0);
            schedule(seed, kind, total, |dt, restore| {
                let old = ring.buffer_mu();
                let s = ring.advance(dt, power, a, b);
                assert_eq!(old + s.grid_in_mu, ring.buffer_mu() + s.upkeep_mu);
                a -= s.feed_a_used_ml;
                b -= s.feed_b_used_ml;
                output += s.plasma_ml_out;
                intake += s.grid_in_mu;
                let (mu, used) = turbine.advance(dt, stock);
                stock -= used;
                energy += mu;
                if restore {
                    ring = Ring::decode(&ring.encode()).unwrap();
                    turbine = Turbine::decode(&turbine.encode()).unwrap();
                }
            });
            assert_eq!((plasma - stock) * 720_000, energy + turbine.credit_mu());
            (
                ring.encode(),
                turbine.encode(),
                a,
                b,
                stock,
                energy,
                intake,
                output,
            )
        };
        let expected = run(0);
        assert_eq!(run(1), expected);
        assert_eq!(run(2), expected);
    }
}
