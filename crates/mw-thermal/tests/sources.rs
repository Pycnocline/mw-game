use mw_thermal::*;

#[test]
fn on_demand_burn_and_one_second_buffer() {
    let oil = heat_of("light_oil").unwrap();
    assert_eq!(milli_heat(oil, 1000), 6_000_000);
    assert_eq!(milli_heat(heat_of("peat").unwrap(), 1), 500_000);
    let mut g = Generator::new(FUEL_GEN_T1);
    assert_eq!(
        g.insert(heat_of("fuel_gas").unwrap(), 1),
        Err(InsertError::WrongClass)
    );
    g.insert(oil, 1000).unwrap();
    assert_eq!(g.advance(10_000, 0), (0, 0));
    for (load, dt) in [(30, 120_000), (12, 300_000)] {
        let mut copy = g.clone();
        assert_eq!(copy.advance(dt, load), (3_600_000, 6_000_000));
        assert_eq!(copy.advance(1000, load), (0, 0));
    }
    let mut copy = g.clone();
    let a = copy.advance(60_000, 30);
    let b = copy.advance(120_000, 15);
    assert_eq!((a.0 + b.0, a.1 + b.1), (3_600_000, 6_000_000));
    let mut copy = g.clone();
    assert_eq!(g.advance(3_000, 7), (21_000, 35_000));
    for _ in 0..30 {
        copy.advance(100, 7);
    }
    assert_eq!(copy, g);
    assert_eq!(g.prime_buffer(), 50_000);
    assert_eq!(g.prime_buffer(), 0);
    assert_eq!(g.buffer_mu(), 30_000);
    assert_eq!(g.advance(1000, 30), (30_000, 0));
}

#[test]
fn refuse_nonfuel_and_reserve_ash_in_groups() {
    let mut f = Incinerator::with_capacity(false, 25);
    assert_eq!(f.accept("stone_dust", 1), Err(InsertError::NotFuel));
    assert_eq!(f.accept("tar_residue", 26), Ok(25));
    let mut copy = f.clone();
    let a = f.advance(100_000, 30, 3);
    assert_eq!(
        (a.energy_mu, a.ash_out, a.solids_burnt, f.ash_count()),
        (3_000_000, 2, 25, 5)
    );
    let a = copy.advance(40_000, 30, 1);
    assert_eq!(
        (a.solids_burnt, a.ash_out, a.state),
        (10, 1, IncineratorState::AshFull)
    );
    assert_eq!(copy.advance(1_000, 30, 0).energy_mu, 0);
    assert_eq!(copy.advance(4_000, 30, 1).solids_burnt, 1);
    assert!(copy.ash_reserved());
    let mut liquid = Incinerator::new(true);
    liquid.accept("waste_solvent", 100).unwrap();
    let a = liquid.advance(1000, 270, 0);
    assert_eq!((a.energy_mu, a.ash_out), (110_000, 0));
}

#[test]
fn weather_windows_and_sites() {
    for (wind, cu) in [(Wind::Calm, 1368), (Wind::Normal, 2280), (Wind::Gale, 3000)] {
        assert_eq!(wind_output_cu(24, 30, 5, wind), cu);
    }
    assert_eq!(wind_output_cu(24, 50, 5, Wind::Normal), 2736);
    assert_eq!(wind_output_cu(24, i32::MIN, 0, Wind::Normal), 0);
    assert_eq!(wind_output_cu(24, 30, 100, Wind::Normal), 0);
    for i in 0..1000 {
        let t = i * WEATHER_WINDOW_MS;
        assert_eq!(wind_at(345, t), wind_at(345, t + WEATHER_WINDOW_MS - 1));
        assert_eq!(raining_at(99, t), raining_at(99, t + 11));
    }
    assert_eq!(water_output_cu(150, 6), 900);
    assert_eq!(water_output_cu(150, 8), 1200);
    assert_eq!(geothermal_slots_free(4), 0);
    assert_eq!(geothermal_slots_free(3), 1);
}

#[test]
fn solar_integral_crosses_days_and_preserves_fraction() {
    assert_eq!(solar_energy_mu(6, 0, DAY_MS, false), 3_600_000);
    assert_eq!(solar_energy_mu(6, 0, DAY_MS, true), 1_440_000);
    assert_eq!(storage_for_constant_load(6, 3), (1_620_000, 90_000));
    assert_eq!(sun_coefficient_permille(60_000), 500);
    assert_eq!(sun_coefficient_permille(660_000), 500);
    assert_eq!(sun_coefficient_permille(720_000), 0);
    for peak in [6, 24, 96] {
        for rain in [false, true] {
            let total = solar_energy_mu(peak, 13, DAY_MS * 3 + 9, rain);
            let mut now = 13;
            let mut sum = 0;
            while now < DAY_MS * 3 + 9 {
                let end = (now + 593).min(DAY_MS * 3 + 9);
                sum += solar_energy_mu(peak, now, end, rain);
                now = end;
            }
            assert_eq!(sum, total);
        }
    }
}

#[test]
fn more_heat_per_volume_needs_no_more_fuel_for_the_same_load() {
    let mut previous = u64::MAX;
    for id in ["plant_oil", "light_oil", "refined_fuel", "high_energy_fuel"] {
        let fuel = heat_of(id).unwrap();
        let mut g = Generator::new(FUEL_GEN_T1);
        g.insert(fuel, 1000).unwrap();
        let (energy, heat) = g.advance(10_000, 30);
        assert_eq!(energy, 300_000);
        let volume = heat.div_ceil(milli_heat(fuel, 1));
        assert!(volume <= previous);
        previous = volume;
    }
}
