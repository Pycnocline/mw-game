use mw_reactor::enriched::*;

fn reactor(fuel: usize, booster: bool) -> Reactor {
    let mut r = Reactor::new(fuel, booster);
    *r.tanks_mut() = Tanks {
        fuel_ul: 1_000_000,
        coolant_ul: 2_000_000,
        booster_ul: 100_000,
        waste_room_ul: 1_000_000,
    };
    r
}

#[test]
fn table_matches_actual_debits() {
    assert_eq!(FUELS.map(|s| s.units_per_ml), [600, 1800, 5400, 16200]);
    for (fuel, boost, ml, extra) in [(0, false, 270, 0), (1, false, 90, 0), (0, true, 180, 18)] {
        assert_eq!(burn_table(fuel, boost, 1620, 100), (ml, 1620, extra));
        let mut r = reactor(fuel, boost);
        let before = r.clone();
        assert_eq!(r.advance(100_000, 0, 20_000).energy_mu, 0);
        assert_eq!(r, before);
        assert_eq!(r.advance(100_000, 1620, 20_000).energy_mu, 162_000_000);
        let t = r.tanks();
        assert_eq!(t.fuel_ul, 1_000_000 - ml * 1000);
        assert_eq!(t.coolant_ul, 380_000);
        assert_eq!(t.booster_ul, 100_000 - extra * 1000);
        assert_eq!(t.waste_room_ul, t.fuel_ul);
    }
}

#[test]
fn feed_throttle_and_recovery() {
    let mut r = reactor(0, false);
    assert_eq!(
        r.advance(1000, 1620, 10_000),
        Out {
            energy_mu: 1_000_000,
            limit: Limit::Coolant
        }
    );
    assert_eq!(
        r.advance(1, 1620, 20_000),
        Out {
            energy_mu: 1620,
            limit: Limit::None
        }
    );
    assert_eq!(
        r.advance(1, 3000, 30_000),
        Out {
            energy_mu: 2430,
            limit: Limit::PortCap
        }
    );
    r.tanks_mut().coolant_ul = 0;
    let out = r.advance(1, 1620, 20_000);
    assert_eq!(out.limit, Limit::Coolant);
    assert_eq!(out.energy_mu, 50);
}

#[test]
fn waste_reservation_includes_last_fraction_of_a_microliter() {
    let mut r = reactor(0, false);
    r.tanks_mut().waste_room_ul = 40_000;
    let a = r.advance(9876, 2430, 25_000);
    assert_eq!(a.energy_mu, 23_998_680);
    assert_eq!(r.fuel_credit_mu(), 120);
    let mut resumed = Reactor::decode(&r.encode()).unwrap();
    assert_eq!(
        resumed.advance(1, 2430, 25_000),
        Out {
            energy_mu: 1320,
            limit: Limit::WasteFull
        }
    );
    assert_eq!(resumed.tanks().waste_room_ul, 0);
    assert_eq!(resumed.tanks().coolant_ul, 1_760_000);
    assert_eq!(resumed.tanks().fuel_ul, 960_000);
    assert_eq!(
        resumed.advance(1, 2430, 25_000),
        Out {
            energy_mu: 0,
            limit: Limit::WasteFull
        }
    );
    resumed.tanks_mut().waste_room_ul = 10_000;
    assert_eq!(resumed.advance(1, 2430, 25_000).energy_mu, 2430);
}

#[test]
fn fuel_and_booster_budgets_finish_without_rounding_loss() {
    let mut r = reactor(0, true);
    r.tanks_mut().booster_ul = 1;
    assert_eq!(
        r.advance(1000, 2430, 25_000),
        Out {
            energy_mu: 9000,
            limit: Limit::NoFuel
        }
    );
    let mut r = reactor(0, false);
    r.tanks_mut().fuel_ul = 1;
    assert_eq!(
        r.advance(1, 2430, 25_000),
        Out {
            energy_mu: 600,
            limit: Limit::NoFuel
        }
    );
}
