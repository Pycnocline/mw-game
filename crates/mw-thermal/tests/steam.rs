use mw_thermal::*;

fn open() -> BoilerIo {
    BoilerIo {
        water_ml_s: 1000,
        steam_room_ml: 10_000,
        steam_wanted_ml_s: 1000,
        fuel_mheat: 100_000_000,
    }
}
#[test]
fn cold_start_and_full_tank_throttling() {
    let mut b = Boiler::new(SMALL_BOILER);
    let mut io = open();
    let a = b.advance(100_000, &io);
    assert_eq!(
        (a.heat_ppm, a.steam_ml, a.fuel_used_mheat),
        (1_000_000, 1_000, 2_000_000)
    );
    assert_eq!(b.lost_to_warmup_ml(), 1_000);
    io.steam_room_ml -= a.steam_ml;
    let a = b.advance(450_000, &io);
    assert_eq!(a.steam_ml, 9_000);
    io.steam_room_ml = 0;
    assert_eq!(b.advance(20_000, &io).fuel_used_mheat, 0);
    assert_eq!(b.heat_permille(), 900);
    assert_eq!(b.saved_by_throttle_mheat(), 400_000);
    let mut fast = Boiler::new(SMALL_BOILER);
    assert_eq!(fast.advance(570_000, &open()).steam_ml, 10_000);
    assert_eq!(b, fast);
    io.steam_room_ml = 1_000;
    assert_eq!(b.advance(1_000, &io).steam_ml, 18);
    assert_eq!(b.heat_permille(), 910);
}
#[test]
fn water_loss_and_brick_fractional_fuel() {
    let mut b = Boiler::new(SMALL_BOILER);
    let mut io = open();
    b.advance(100_000, &io);
    io.water_ml_s = 10;
    let a = b.advance(30_000, &io);
    assert_eq!(
        (a.steam_ml, a.fuel_used_mheat, b.heat_permille()),
        (300, 300_000, 1000)
    );
    io.water_ml_s = 0;
    assert_eq!(b.advance(10_000, &io).fuel_used_mheat, 0);
    assert_eq!(b.heat_permille(), 950);
    io.water_ml_s = 20;
    assert_eq!(b.advance(1000, &io).steam_ml, 19);

    let mut b = Boiler::new(brick_boiler(4));
    let mut io = open();
    io.steam_room_ml = 100_000;
    b.advance(100_000, &io);
    assert_eq!(b.advance(1_000, &io).fuel_used_mheat, 160_000);
    io.steam_wanted_ml_s = 40;
    let mut split = b.clone();
    let out = b.advance(60_000, &io);
    assert_eq!((out.fuel_used_mheat, out.steam_ml), (1_600_000, 2_400));
    let heat: u64 = (0..60_000)
        .map(|_| split.advance(1, &io).fuel_used_mheat)
        .sum();
    assert_eq!(heat, out.fuel_used_mheat);
    assert_eq!(b, split);
    let mut engine = SteamEngine::default();
    assert_eq!(engine.advance(1000, 20, 40), (10_000, 40));
    assert_eq!(engine.advance(1000, 20, 20), (5_000, 20));
}

fn offer(flow: u64) -> TurbineIo {
    TurbineIo {
        valve_ml_s: flow,
        steam_in_tank_ml: 0,
        upstream_ml_s: flow,
        load_units_s: 1000,
        port_cap: 270,
        water_room_ml: u64::MAX,
    }
}
#[test]
fn all_rotor_curves_are_monotone_and_symmetric() {
    for r in ROTORS {
        let f = r.best_ml_s;
        assert_eq!(efficiency_permille(&r, f, false), r.peak_permille);
        assert_eq!(
            efficiency_permille(&r, f / 2, false),
            3 * r.peak_permille / 4
        );
        for i in 1..=3 * f / 2 {
            let prev = efficiency_permille(&r, i - 1, false);
            let current = efficiency_permille(&r, i, false);
            if i <= f {
                assert!(current >= prev)
            } else {
                assert!(current <= prev)
            }
            assert_eq!(current, efficiency_permille(&r, 2 * f - i, false));
        }
    }
}

#[test]
fn valve_and_load_define_distinct_limits() {
    for (f, e, out) in [(400, 800, 160), (200, 600, 60), (600, 600, 180)] {
        let mut t = Turbine::new(ROTORS[1]);
        let mut io = offer(f);
        io.upstream_ml_s = 700;
        assert_eq!(efficiency_permille(&ROTORS[1], f, false), e);
        let s = t.advance(1000, &io);
        assert_eq!(
            (s.energy_mu, s.steam_used_ml, s.steam_left_ml),
            (out * 1000, f, 700 - f)
        );
    }
    let mut t = Turbine::new(ROTORS[1]);
    let mut io = offer(400);
    io.load_units_s = 100;
    let s = t.advance(1000, &io);
    assert_eq!(
        (s.energy_mu, s.steam_used_ml, s.limit),
        (100_000, 250, TurbineLimit::Load)
    );
    t.swap_rotor(ROTORS[3]);
    let mut io = offer(1600);
    let s = t.advance(1000, &io);
    assert_eq!(
        (s.energy_mu, s.steam_used_ml, s.limit),
        (270_000, 600, TurbineLimit::PortCap)
    );
    io.port_cap = 810;
    let s = t.advance(1000, &io);
    assert_eq!((s.energy_mu, s.steam_used_ml), (720_000, 1600));
}
#[test]
fn exact_wear_time_and_condensate_stop() {
    let mut t = Turbine::new(ROTORS[1]);
    let mut io = offer(400);
    t.advance(39 * 3_600_000, &io);
    assert!(t.wear_warning());
    let last = t.advance(3_600_000, &io);
    assert!(last.worn);
    assert_eq!(last.energy_mu, 160 * 3_600_000);
    assert_eq!(t.advance(400_000, &io).energy_mu, 80 * 400_000);
    t.swap_rotor(ROTORS[1]);
    io.water_room_ml = 1_800;
    let s = t.advance(5_000, &io);
    assert_eq!(
        (s.energy_mu, s.water_out_ml, s.limit),
        (800_000, 1_800, TurbineLimit::CondensateFull)
    );
    io.water_room_ml = 0;
    assert_eq!(t.advance(1_000, &io).energy_mu, 0);
    assert_eq!(t.run_ms(), 5_000);
}
