//! 增量快照必须与存读档重建的完整快照逐字段一致，且不改变世界摘要的推进结果。

use mw_mod_thermal::{ThermalModule, ThermalSnapshot, THERMAL_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build() -> World {
    let mut set = ModuleSet::new();
    set.add(ThermalModule);
    set.build(WorldConfig {
        seed: 5,
        tick_ms: 50,
        threads: 1,
    })
    .unwrap()
}

fn full(w: &mut World) -> ThermalSnapshot {
    let mut s = MemoryStore::default();
    w.save(&mut s).unwrap();
    let mut fresh = build();
    fresh.load(&mut s).unwrap();
    fresh.snapshot::<ThermalSnapshot>().unwrap().1.clone()
}

#[test]
fn refresh_matches_full_snapshot_after_every_step() {
    let mut w = build();
    let steps: &[(&str, u64)] = &[
        ("boiler_add 1 3 4000 180 180", 50),
        ("fuel_add 1 coal 10", 500),
        ("turbine_add 1 iron 1 200 120 200", 1000),
        ("solar_add 2 20", 300),
        ("wind_add 3 16 10 0", 2000),
        ("fuel_add 1 coal 10", 50),
        ("", 5000),
        ("nonsense", 100),
    ];
    for (i, (text, ms)) in steps.iter().enumerate() {
        if !text.is_empty() {
            let expected_revision = w.revision(THERMAL_ID).unwrap();
            let _ = w.submit(RawCmd {
                player: 1,
                op: i as u64 + 1,
                expected_revision,
                target: THERMAL_ID.into(),
                payload: text.as_bytes().to_vec(),
            });
        }
        w.advance(*ms).unwrap();
        let published = w.snapshot::<ThermalSnapshot>().unwrap().1.clone();
        assert_eq!(published, full(&mut w), "第 {i} 步");
    }
}
