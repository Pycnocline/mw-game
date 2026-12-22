//! 整机汽轮机组的固定叶轮。手算：每毫升蒸汽出 效率/2 毫单位，32,000 毫升/秒 × 900/2 = 14,400,000 毫单位/秒；
//! 冷凝水按九成还，28,800 毫升/秒。只有一半蒸汽时效率 900×(2−0.5)/2 = 675‰，
//! 16,000 × 675/2 = 5,400,000 毫单位/秒。

use mw_thermal::{Turbine, TurbineIo, GRAND_ROTOR};

fn io(valve: u64) -> TurbineIo {
    TurbineIo {
        valve_ml_s: valve,
        steam_in_tank_ml: 10_000_000,
        upstream_ml_s: 0,
        load_units_s: 14_580,
        port_cap: 14_580,
        water_room_ml: 10_000_000,
    }
}

#[test]
fn a_full_pool_core_drives_it_to_fourteen_thousand_four_hundred() {
    for step in [10, 50, 1_000, 10_000] {
        let mut t = Turbine::new(GRAND_ROTOR);
        let (mut energy, mut steam, mut water) = (0, 0, 0);
        for _ in 0..10_000 / step {
            let out = t.advance(step, &io(32_000));
            energy += out.energy_mu;
            steam += out.steam_used_ml;
            water += out.water_out_ml;
        }
        assert_eq!(
            (energy, steam, water),
            (144_000_000, 320_000, 288_000),
            "步长 {step}"
        );
    }
}

#[test]
fn half_the_steam_gives_less_than_half_the_power() {
    let out = Turbine::new(GRAND_ROTOR).advance(1_000, &io(16_000));
    assert_eq!(out.energy_mu, 5_400_000);
}

#[test]
fn it_never_wears_and_survives_a_save() {
    let mut t = Turbine::new(GRAND_ROTOR);
    t.advance(1_000_000_000, &io(32_000));
    assert!(!t.worn() && !t.wear_warning());
    assert_eq!(Turbine::decode(&t.encode()), Ok(t.clone()));
    let mut bad = t.encode();
    bad[2] = 5;
    assert!(Turbine::decode(&bad).is_err());
}
