//! 法阵与仪式组（一）玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_rites::magic_ritual_circles_1::*;
use mw_rites::{EnvAltar, Mod, Plant, RiteError, RiteState};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-ritual-circles-1";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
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

fn altar_full() -> EnvAltar {
    // 单一物种 6 株、权重 10：环境分 60，储量 6000。
    let mut a = EnvAltar::new(&[Plant {
        count: 6,
        weight: 10,
    }]);
    a.step(100_000);
    a
}

fn offer(item: &str, n: u32) -> Vec<(String, u32)> {
    vec![(item.to_owned(), n)]
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan[GROUP]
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
    assert_eq!(want.len(), 30);
}

#[test]
fn env_altar_scans_radius_eight() {
    assert_eq!(entry("base:ritual_altar")["fields"]["scan_radius"], 8);
    assert_eq!(mw_rites::ALTAR_RADIUS, 8);
    let a = altar_full();
    assert_eq!((a.cap(), a.regen_per_s(), a.cur()), (6000, 60, 6000));
}

#[test]
fn circles_gate_rituals_by_tier() {
    for (id, radius, tier) in CIRCLES {
        let e = entry(id);
        assert_eq!(e["fields"]["radius"], radius);
        assert_eq!(e["fields"]["ritual_tier"], tier);
    }
    for r in RITUALS {
        assert_eq!(entry(r.id)["fields"]["ritual_tier"], r.tier, "{}", r.id);
    }
    let mut a = altar_full();
    let mut have = BTreeMap::new();
    // 半径 3 的法阵只支持一阶，二阶仪式被拒绝且不扣储量。
    assert!(launch(&mut a, 3, "base:ritual_growth", 100, 0, &mut have, &[]).is_ok());
    assert_eq!(a.cur(), 5900);
    let r = launch(&mut a, 3, "base:ritual_tempo", 100, 0, &mut have, &[]);
    assert!(matches!(r, Err(RiteError::TierTooLow(_))));
    assert!(launch(&mut a, 5, "base:ritual_tempo", 100, 0, &mut have, &[]).is_ok());
    let r = launch(&mut a, 5, "base:ritual_field_echo", 100, 0, &mut have, &[]);
    assert!(matches!(r, Err(RiteError::TierTooLow(_))));
    assert!(launch(&mut a, 7, "base:ritual_field_echo", 100, 0, &mut have, &[]).is_ok());
    assert_eq!(a.cur(), 5700);
    assert!(launch(&mut a, 7, "base:ritual_nothing", 1, 0, &mut have, &[]).is_err());
}

#[test]
fn offering_stands_and_atomic_launch() {
    assert_eq!(
        entry("base:ritual_offering_stand")["fields"]["max_per_circle"],
        4
    );
    let mut a = altar_full();
    let mut have = BTreeMap::from([("base:herb_bundle".to_owned(), 3u32)]);
    let need = offer("base:herb_bundle", 5);
    // 供奉物不足：预览列出缺 2，启动失败且储量与供奉物都不动。
    let p = preview(&a, 200, &have, &need);
    assert_eq!(
        (p.missing_env, p.missing_offerings),
        (0, vec![("base:herb_bundle".to_owned(), 2)])
    );
    assert!(launch(&mut a, 3, "base:ritual_growth", 200, 4, &mut have, &need).is_err());
    assert_eq!((a.cur(), have["base:herb_bundle"]), (6000, 3));
    // 超过 4 座供奉台拒绝。
    let r = launch(&mut a, 3, "base:ritual_growth", 200, 5, &mut have, &[]);
    assert!(matches!(r, Err(RiteError::OverLimit(_))));
    // 补足后一次消耗：储量 6000 - 200，供奉物 7 - 5。
    have.insert("base:herb_bundle".to_owned(), 7);
    launch(&mut a, 3, "base:ritual_growth", 200, 4, &mut have, &need).unwrap();
    assert_eq!((a.cur(), have["base:herb_bundle"]), (5800, 2));
    // 储量不足：缺口 = 成本 - 当前。
    let r = launch(&mut a, 3, "base:ritual_growth", 5900, 0, &mut have, &[]);
    assert_eq!(r, Err(RiteError::Insufficient(100)));
    assert_eq!(preview(&a, 5900, &have, &[]).missing_env, 100);
}

#[test]
fn timed_ritual_numbers() {
    let calm = entry("base:ritual_calm");
    assert_eq!(calm["fields"]["duration_ms"], CALM_MS);
    assert_eq!(CALM_MS, 10 * 60 * 1000);
    assert_eq!(TEMPO_MS, 60_000);
    // 速度 +10%：110 秒的活 100 秒做完，11 毫秒向上取整为 10。
    assert_eq!(tempo_time_ms(110_000), 100_000);
    assert_eq!(tempo_time_ms(11), 10);
    assert_eq!(entry("base:ritual_tempo")["fields"]["speed_pct_delta"], 10);
}

#[test]
fn field_echo_restores_quarter_once_per_half_hour() {
    let mut z = FieldEcho::default();
    // 上限 2000、当前 300：+500 = 800。
    assert_eq!(z.restore(1_000, 300, 2000), Ok(800));
    assert!(matches!(
        z.restore(1_000 + 1_799_999, 0, 2000),
        Err(RiteError::Refused(_))
    ));
    // 满 30 分钟后可再用；接近上限时不溢出。
    assert_eq!(z.restore(1_000 + 1_800_000, 1900, 2000), Ok(2000));
    let back = FieldEcho::from_bytes(&z.to_bytes()).unwrap();
    assert_eq!(back, z);
    assert_eq!(
        entry("base:ritual_field_echo")["fields"]["cooldown_ms"],
        ECHO_COOLDOWN_MS
    );
}

#[test]
fn cauldron_capacity_is_six_points() {
    assert_eq!(entry("base:brew_cauldron")["fields"]["capacity_points"], 6);
    // 基料 2 + 延时 1 + 增强 2 = 5，再加扩散(2)超出 6 被拒且不变。
    let mut b = Brew::new();
    b.set_base(Base::Swift).unwrap();
    b.add(Mod::Delay).unwrap();
    b.add(Mod::Boost).unwrap();
    assert_eq!(b.used(), 5);
    assert_eq!(b.add(Mod::Spread), Err(RiteError::NoCapacity));
    assert_eq!(b.used(), 5);
    b.add(Mod::Delay).unwrap();
    let p = b.finish().unwrap();
    assert_eq!(
        (p.duration_mult, p.strength_bonus, p.area, p.bottles),
        (4, 1, false, 1)
    );
    assert_eq!(p.base.potion_id(), "base:potion_swift");
}

#[test]
fn brew_requires_one_base_and_spread_is_area() {
    let mut b = Brew::new();
    assert!(b.add(Mod::Delay).is_err());
    assert!(b.finish().is_err());
    b.set_base(Base::Keen).unwrap();
    assert!(matches!(b.set_base(Base::Hardy), Err(RiteError::Full(_))));
    b.add(Mod::Spread).unwrap();
    let p = b.finish().unwrap();
    assert_eq!((p.duration_mult, p.strength_bonus, p.area), (1, 0, true));
    for (base, bid) in [
        (Base::Swift, "base:brew_base_swift"),
        (Base::Light, "base:brew_base_light"),
        (Base::Hardy, "base:brew_base_hardy"),
        (Base::Keen, "base:brew_base_keen"),
        (Base::Deft, "base:brew_base_deft"),
    ] {
        assert_eq!(base.id(), bid);
        assert_eq!(entry(bid)["fields"]["points"], 2);
        assert_eq!(entry(bid)["fields"]["potion"], base.potion_id());
    }
    assert_eq!(entry("base:brew_mod_extend")["fields"]["points"], 1);
    assert_eq!(entry("base:brew_mod_amplify")["fields"]["points"], 2);
    assert_eq!(entry("base:brew_mod_spread")["fields"]["points"], 2);
}

#[test]
fn deft_cuts_craft_time_twenty_percent() {
    assert_eq!(deft_craft_ms(10_000), 8_000);
    assert_eq!(deft_craft_ms(11), 9);
    assert_eq!(
        entry("base:brew_base_deft")["fields"]["craft_time_pct_delta"],
        -20
    );
    assert!(entry("base:potion_bottle")["provisional"]
        .as_bool()
        .unwrap());
}
