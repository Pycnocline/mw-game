//! 轨道位与参考实现的比对。期望值取自 tools/worldgen_oracle.py 生成的固件。

use mw_oredist::orbit::{orbit_slots_in, station_allowed, OrbitKind};
use serde_json::{json, Value};

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/worldgen/late-placement-v1.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn slots_match_the_reference() {
    let (mut gas, mut rock) = (0, 0);
    for c in fixture()["orbits"].as_array().unwrap() {
        let region = c["region"].as_str().unwrap();
        let r: Vec<i64> = serde_json::from_value(c["rect"].clone()).unwrap();
        let got: Vec<Value> = orbit_slots_in(
            region,
            c["seed"].as_i64().unwrap(),
            [r[0], r[1], r[2], r[3]],
        )
        .into_iter()
        .map(|s| {
            assert_eq!(s.region, region);
            let kind = match s.kind {
                OrbitKind::Gas => "gas",
                OrbitKind::Rock => "rock",
            };
            gas += usize::from(s.kind == OrbitKind::Gas);
            rock += usize::from(s.kind == OrbitKind::Rock);
            json!([s.pos[0], s.pos[1], s.pos[2], kind])
        })
        .collect();
        assert_eq!(Value::from(got), c["slots"], "{c}");
        assert_eq!(station_allowed(region), region != "home");
    }
    assert!(gas > 20 && rock > 20, "{gas} {rock}");
}

#[test]
fn reversed_or_unbounded_rectangles_are_empty_and_slots_keep_apart() {
    assert!(orbit_slots_in("deep", 1, [1, 0, 0, 0]).is_empty());
    assert!(orbit_slots_in("deep", 1, [i64::MIN, 0, i64::MAX, 0]).is_empty());
    let all = orbit_slots_in("deep", 9, [-6000, -6000, 6000, 6000]);
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let (dx, dz) = (a.pos[0] - b.pos[0], a.pos[2] - b.pos[2]);
            assert!(dx * dx + dz * dz >= 192 * 192, "{a:?} {b:?}");
        }
    }
}
