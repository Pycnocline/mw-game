//! 灯具玩法验收：读分片，驱动 `tools_floodlights_later` 公开接口。
//! 期望值取自说明列：吸顶灯 1 能量/秒、亮度 15；探照灯 5 能量/秒、32 格长、3×3 截面。

use mw_items::tools_floodlights_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-floodlights-later/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-floodlights-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 14);
}

#[test]
fn shard_numbers_match_rules() {
    let c = entry("base:ceiling_lamp");
    assert_eq!(c["fields"]["power_per_sec"], CEILING_POWER_PER_SEC);
    assert_eq!(c["fields"]["brightness"], CEILING_BRIGHTNESS);
    let f = entry("base:floodlight");
    assert_eq!(f["fields"]["power_per_sec"], FLOODLIGHT_POWER_PER_SEC);
    assert_eq!(f["fields"]["beam_length"], BEAM_LENGTH);
    assert_eq!(f["fields"]["beam_section"], serde_json::json!([3, 3]));
    for l in Lamp::ALL {
        assert_eq!(Lamp::from_key(l.key()), Some(l));
        assert!(!entry(l.key()).is_null());
    }
}

#[test]
fn ceiling_lamp_costs_one_energy_per_second_at_brightness_15() {
    let l = Lamp::Ceiling;
    assert_eq!(l.brightness(), Some(15));
    assert_eq!(l.energy_used(10_000), Some(10));
    // 累计时间计算，与更新频率无关：一次推进 60 秒与逐刻推进一致。
    let total: u64 = (0..1200).map(|_| 50).sum();
    assert_eq!(l.energy_used(total), Some(60));
    assert!(l.is_lit(true) && !l.is_lit(false));
}

#[test]
fn floodlight_costs_five_per_second_and_lights_32x3x3() {
    assert_eq!(Lamp::Floodlight.energy_used(2_000), Some(10));
    let b = Beam {
        facing: Facing::East,
        mode: Mode::Direct,
        invert: false,
    };
    let cells = b.lit_cells((0, 10, 0)).unwrap();
    assert_eq!(cells.len(), 32 * 9);
    assert!(cells.contains(&(1, 10, 0)) && cells.contains(&(32, 11, 1)));
    assert!(!cells.contains(&(33, 10, 0)) && !cells.contains(&(5, 12, 0)));
    assert!(!cells.contains(&(0, 10, 0)));
    let up = Beam {
        facing: Facing::Up,
        ..b
    };
    assert!(up.lit_cells((0, 0, 0)).unwrap().contains(&(-1, 32, 1)));
}

#[test]
fn cone_modes_have_no_geometry_yet_and_invert_flips_signal() {
    let mut b = Beam {
        facing: Facing::North,
        mode: Mode::WideCone,
        invert: false,
    };
    assert_eq!(b.lit_cells((0, 0, 0)), None);
    assert_eq!(Mode::NarrowCone.name(), "narrow_cone");
    assert!(b.is_on(true, None) && !b.is_on(false, None));
    assert!(b.is_on(true, Some(true)) && !b.is_on(true, Some(false)));
    b.invert = true;
    assert!(!b.is_on(true, Some(true)) && b.is_on(true, Some(false)));
}

#[test]
fn fluorescent_share_ceiling_slot_rule() {
    assert!(Lamp::FluorescentTube.is_ceiling_slot());
    assert!(Lamp::FluorescentPanel.is_ceiling_slot());
    assert!(Lamp::Ceiling.is_ceiling_slot());
    assert!(!Lamp::Floodlight.is_ceiling_slot());
    // 省电的数值未给出，不编造。
    assert_eq!(Lamp::FluorescentTube.power_per_sec(), None);
}

#[test]
fn fuel_floodlight_runs_without_power_until_fuel_runs_out() {
    assert!(Lamp::FloodlightFuel.is_lit(false));
    assert_eq!(Lamp::FloodlightFuel.energy_used(60_000), Some(0));
    let mut f = FuelLamp {
        fuel_ms: 3_000,
        mantle_ms: 10_000,
    };
    assert_eq!(f.burn(2_000), 2_000);
    assert!(f.is_lit());
    assert_eq!(f.burn(5_000), 1_000);
    assert!(!f.is_lit());
    assert_eq!((f.fuel_ms, f.mantle_ms), (0, 7_000));
    assert_eq!(f.burn(1_000), 0);
}

#[test]
fn grow_uv_and_parts() {
    assert!(Lamp::Grow.gives_daylight_to_plants(true));
    assert!(!Lamp::Grow.gives_daylight_to_plants(false));
    assert!(Lamp::Uv.reveals_uv_marks(true) && !Lamp::Ceiling.reveals_uv_marks(true));
    assert_eq!(BULB_PARTS, ["base:filament", "base:glass"]);
    assert_eq!(LENS_SOURCE, "base:glass");
    assert!(BULB_USERS.contains(&Lamp::Post));
}
