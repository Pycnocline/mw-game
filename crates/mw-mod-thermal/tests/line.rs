//! 真实操作、结算边界与跨线程存档继续运行。
use mw_mod_thermal::{ThermalModule, ThermalSnapshot, THERMAL_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(ThermalModule)
        .build(WorldConfig {
            threads,
            ..WorldConfig::default()
        })
        .unwrap()
}
fn cmd(w: &World, op: u64, payload: &str) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        target: THERMAL_ID.into(),
        payload: payload.as_bytes().to_vec(),
        expected_revision: w.revision(THERMAL_ID).unwrap(),
    }
}
fn view(w: &World) -> &ThermalSnapshot {
    w.snapshot::<ThermalSnapshot>().unwrap().1
}
fn setup(ops: &[&str]) -> World {
    let mut w = world(1);
    for (id, op) in ops.iter().enumerate() {
        let c = cmd(&w, id as u64, op);
        let r = w.submit(c.clone()).unwrap();
        assert_eq!(w.submit(c).unwrap(), r);
    }
    w
}
fn round_trip(w: &mut World) {
    let mut save = MemoryStore::default();
    w.save(&mut save).unwrap();
    for n in [1, 2, 4, 8] {
        let mut resumed = world(n);
        resumed.load(&mut save).unwrap();
        assert_eq!(view(w), view(&resumed));
        let mut full = world(1);
        full.load(&mut save).unwrap();
        full.advance(2471).unwrap();
        for dt in [3, 561, 1000, 907] {
            resumed.advance(dt).unwrap();
        }
        assert_eq!(view(&full), view(&resumed));
        assert_eq!(full.digest(), resumed.digest());
    }
}
#[test]
fn fuels_and_river_keep_fractional_output() {
    let mut w = setup(&[
        "generator_add 1 gas 30",
        "generator_fuel 1 fuel_gas 1",
        "river_add 2 125 4",
    ]);
    let before = w.digest();
    assert!(w.submit(cmd(&w, 333, "generator_fuel 1 coal 1")).is_err());
    assert_eq!(before, w.digest());
    w.advance(50).unwrap();
    round_trip(&mut w);
    w.advance(29_950).unwrap();
    assert_eq!(view(&w).total_energy_mu, 151_800);
    assert_eq!(view(&w).total_fuel_mheat, 0);
}
#[test]
fn active_boilers_continue_after_world_restore() {
    let mut w = setup(&[
        "boiler_add 1 3 4000 180 180",
        "fuel_add 1 coal 10",
        "turbine_add 1 iron 1 200 120 200",
        "wind_add 3 16 10 0",
    ]);
    w.advance(15_123).unwrap();
    round_trip(&mut w);
}
