use mw_thermal::*;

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
fn boiler_integral_and_ledgers_match_millisecond_path() {
    for seed in 0..500 {
        let mut r = Dice(seed);
        let spec = if seed % 2 == 0 {
            SMALL_BOILER
        } else {
            brick_boiler(2 + r.next(8) as u32)
        };
        let mut start = Boiler::new(spec);
        let open = BoilerIo {
            water_ml_s: 1000,
            steam_room_ml: 100_000,
            steam_wanted_ml_s: 1000,
            fuel_mheat: 100_000_000,
        };
        start.advance(100_000 - r.next(500), &open);
        start.advance(
            r.next(11),
            &BoilerIo {
                water_ml_s: 0,
                ..open
            },
        );
        let io = BoilerIo {
            water_ml_s: r.next(700),
            steam_room_ml: r.next(200),
            steam_wanted_ml_s: r.next(600),
            fuel_mheat: 40 * r.next(10000),
        };
        let total = r.next(1000) + 1;
        let run = |kind| {
            let mut b = start.clone();
            let mut offer = io.clone();
            schedule(seed, kind, total, |dt, save| {
                let out = b.advance(dt, &offer);
                offer.steam_room_ml -= out.steam_ml;
                offer.fuel_mheat -= out.fuel_used_mheat;
                assert_eq!(out.steam_ml, out.water_used_ml);
                if save {
                    b = Boiler::decode(&b.encode()).unwrap()
                }
            });
            let output = u128::from(io.steam_room_ml - offer.steam_room_ml) * 2_000_000_000
                + u128::from(b.steam_half_nl());
            let input = u128::from(io.fuel_mheat - offer.fuel_mheat)
                * u128::from(spec.efficiency_pct)
                * 40_000;
            assert_eq!(
                input + u128::from(start.steam_half_nl()) + u128::from(start.credit_half_nl()),
                output + u128::from(b.credit_half_nl()) + b.warm_loss_half_nl()
                    - start.warm_loss_half_nl()
            );
            (b.encode(), offer)
        };
        let base = run(0);
        assert_eq!(run(1), base, "seed {seed}");
        assert_eq!(run(2), base);
        let output = io.steam_room_ml - base.1.steam_room_ml;
        let mut more = io.clone();
        more.water_ml_s += 10;
        more.steam_room_ml += 5;
        assert!(start.advance(total, &more).steam_ml >= output);
    }
}
#[test]
fn turbine_stock_and_credits_match_millisecond_path() {
    for seed in 0..500 {
        let mut r = Dice(seed);
        let mut t = Turbine::new(ROTORS[r.next(4) as usize]);
        if r.next(2) == 0 {
            t.superheat = Some(SuperheatSpec {
                boost_permille: 1140,
                extra_heat_per_ml: 10,
            })
        }
        let io = TurbineIo {
            valve_ml_s: r.next(2500),
            steam_in_tank_ml: r.next(250),
            upstream_ml_s: r.next(2300),
            load_units_s: r.next(900),
            port_cap: r.next(900),
            water_room_ml: r.next(400),
        };
        let total = r.next(600) + 1;
        let run = |kind| {
            let mut t = t.clone();
            let mut offer = io.clone();
            let (mut energy, mut steam) = (0, 0);
            schedule(seed, kind, total, |dt, save| {
                let out = t.advance(dt, &offer);
                offer.water_room_ml -= out.water_out_ml;
                offer.steam_in_tank_ml = out.steam_left_ml;
                energy += out.energy_mu;
                steam += out.steam_used_ml;
                if save {
                    t = Turbine::decode(&t.encode()).unwrap()
                }
            });
            (t.encode(), energy, steam, offer)
        };
        let base = run(0);
        assert_eq!(run(1), base, "seed {seed}, {io:?}, dt {total}");
        assert_eq!(run(2), base);
    }
}

#[test]
fn fuel_and_ash_ledgers_are_split_independent() {
    for seed in 0..500 {
        let mut r = Dice(seed);
        let mut g = Generator::new(FUEL_GEN_T2);
        g.insert(heat_of("light_oil").unwrap(), r.next(15)).unwrap();
        if r.next(2) == 1 {
            g.prime_buffer();
        }
        let mut f = Incinerator::new(r.next(2) == 0);
        f.accept("sawdust", r.next(20)).unwrap();
        f.accept("waste_solvent", r.next(20)).unwrap();
        f.accept("straw", r.next(20)).unwrap();
        let mut engine = SteamEngine::default();
        engine.advance(19, 3, 7);
        let total = r.next(1400) + 1;
        let load = r.next(300);
        let room = r.next(3);
        let run = |kind| {
            let mut engine = engine.clone();
            let mut g = g.clone();
            let mut f = f.clone();
            let (
                mut generated,
                mut burnt,
                mut burned_items,
                mut incin,
                mut ash,
                mut volume,
                mut steam,
            ) = (0, 0, 0, 0, 0, 0, 0);
            let old = g.buffer_x100();
            schedule(seed, kind, total, |dt, save| {
                let (energy, heat) = g.advance(dt, load);
                generated += energy;
                burnt += heat;
                let out = f.advance(dt, load, room - ash);
                ash += out.ash_out;
                incin += out.energy_mu;
                burned_items += out.solids_burnt;
                let (mu, used) = engine.advance(dt, load, 10 - volume);
                steam += mu;
                volume += used;
                if save {
                    g = Generator::decode(&g.encode()).unwrap();
                    f = Incinerator::decode(&f.encode()).unwrap();
                    engine = SteamEngine::decode(&engine.encode()).unwrap();
                }
            });
            assert_eq!(generated * 100 + g.buffer_x100(), old + burnt * 60);
            assert_eq!(burned_items, 10 * ash + u64::from(f.ash_count()));
            (
                g.encode(),
                f.encode(),
                engine.encode(),
                generated,
                burnt,
                incin,
                ash,
                volume,
                steam,
            )
        };
        let base = run(0);
        assert_eq!(run(1), base, "seed {seed}");
        assert_eq!(run(2), base);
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
fn devices_reject_truncation_wrong_versions_and_trailing_bytes() {
    damaged(Boiler::new(SMALL_BOILER).encode(), Boiler::decode);
    damaged(Generator::new(GAS_GEN_T1).encode(), Generator::decode);
    damaged(Incinerator::default().encode(), Incinerator::decode);
    damaged(SteamEngine::default().encode(), SteamEngine::decode);
    damaged(Turbine::new(ROTORS[0]).encode(), Turbine::decode);
}
