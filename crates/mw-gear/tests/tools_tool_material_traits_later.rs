//! 工具材料后期组玩法验收：读分片，驱动 `tools_tool_material_traits_later`。
//! 期望值取自 Issue 说明列（硬度 2/3/4/4、坚韧 4 扣 3、轻巧 +1、自愈每 60 秒 1 点、锋利 +2），手工推导。

use mw_gear::tools_tool_material_traits_later::*;
use mw_gear::{break_time_ms, builtin, Shape};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "tools-tool-material-traits-later";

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
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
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
    assert_eq!(want.len(), 12);
    let mut ids: BTreeSet<String> = DECLS.iter().map(|d| d.id.to_owned()).collect();
    ids.extend(Trait::ALL.iter().map(|t| t.id()));
    ids.insert(Weapon::Sword.id().into());
    ids.insert(Weapon::Spear.id().into());
    ids.insert("base:training_dummy".into());
    assert_eq!(ids, want);
}

#[test]
fn iron_is_hardness_2_without_traits_and_matches_the_table() {
    let e = entry("base:toolmat_iron");
    assert_eq!(
        (e["tier"].as_u64(), e["fields"]["hardness"].as_u64()),
        (Some(2), Some(2))
    );
    assert_eq!(e["fields"]["traits"].as_array().unwrap().len(), 0);
    assert_eq!(e["fields"]["same_tier_as"], "base:toolmat_bronze");
    let table = builtin().unwrap();
    assert!(traits_of(&table, "iron").is_empty());
    assert_eq!(
        table.get("iron").unwrap().tier,
        table.get("bronze").unwrap().tier
    );
}

#[test]
fn nickel_steel_is_hardness_3_high_durability_alloy_with_keen() {
    let e = entry("base:toolmat_nickel_steel");
    assert_eq!(e["fields"]["hardness"], 3);
    assert_eq!(e["fields"]["traits"][0], "keen");
    let table = builtin().unwrap();
    assert_eq!(traits_of(&table, "nickel_steel"), vec![Trait::Keen]);
    let (n, s) = (
        table.get("nickel_steel").unwrap(),
        table.get("steel").unwrap(),
    );
    assert!(n.durability > s.durability, "高耐久");
    assert!(n.efficiency < s.efficiency, "低效率");
}

#[test]
fn titanium_is_hardness_4_with_self_heal() {
    let e = entry("base:toolmat_titanium");
    assert_eq!(
        (e["tier"].as_u64(), e["fields"]["hardness"].as_u64()),
        (Some(4), Some(4))
    );
    assert_eq!(e["fields"]["traits"][0], "regen");
    let table = builtin().unwrap();
    assert_eq!(traits_of(&table, "titanium"), vec![Trait::Regen]);
}

#[test]
fn tungsten_hardness_is_min_of_tier_and_4_with_top_durability() {
    assert_eq!(capped_hardness(5), 4);
    assert_eq!(capped_hardness(3), 3);
    let e = entry("base:toolmat_tungsten");
    assert_eq!(
        (e["tier"].as_u64(), e["fields"]["hardness"].as_u64()),
        (Some(5), Some(4))
    );
    assert_eq!(e["fields"]["traits"][0], "tough");
    let table = builtin().unwrap();
    let top = [
        "wood",
        "flint",
        "bone",
        "bronze",
        "iron",
        "steel",
        "nickel_steel",
        "titanium",
    ]
    .iter()
    .map(|k| table.get(k).unwrap().durability)
    .max()
    .unwrap();
    assert!(table.get("tungsten").unwrap().durability > top);
    assert!(check_table(&table).is_empty(), "{:?}", check_table(&table));
}

#[test]
fn tough_pays_three_of_every_four_uses() {
    let mut c = ToughCounter::default();
    let paid: u32 = (0..8).map(|_| c.spend(&[Trait::Tough])).sum();
    assert_eq!(paid, 6, "8 次只扣 6 次");
    let mut c = ToughCounter::default();
    let seq: Vec<u32> = (0..4).map(|_| c.spend(&[Trait::Tough])).collect();
    assert_eq!(seq, vec![1, 1, 1, 0]);
    assert_eq!(ToughCounter::default().spend(&[]), 1, "没有坚韧每次都扣");
    let e = entry("base:trait_tough");
    assert_eq!(
        (
            e["fields"]["every_uses"].as_u64(),
            e["fields"]["charged_uses"].as_u64()
        ),
        (Some(4), Some(3))
    );
}

#[test]
fn light_adds_one_efficiency_and_shortens_break_time() {
    assert_eq!(efficiency_with(6, &[Trait::Light]), 7);
    assert_eq!(efficiency_with(6, &[Trait::Keen]), 6);
    // 方块值 14：14000 / 6 向上取整 2334；14000 / 7 = 2000
    assert_eq!(break_time_ms(14, 6), 2334);
    assert_eq!(break_time_ms(14, efficiency_with(6, &[Trait::Light])), 2000);
    assert_eq!(entry("base:trait_light")["fields"]["efficiency_bonus"], 1);
}

#[test]
fn conductive_ore_drops_the_smelted_product() {
    let t = [Trait::Conductive];
    assert_eq!(
        ore_drop(&t, "base:iron_ore", Some("base:iron_ingot")),
        "base:iron_ingot"
    );
    assert_eq!(
        ore_drop(&[], "base:iron_ore", Some("base:iron_ingot")),
        "base:iron_ore"
    );
    assert_eq!(ore_drop(&t, "base:coal_ore", None), "base:coal_ore");
    assert_eq!(
        entry("base:trait_conductive")["fields"]["ore_drops_smelted"],
        true
    );
}

#[test]
fn regen_restores_one_point_per_minute_regardless_of_step_size() {
    let t = [Trait::Regen];
    let (mut a, mut wa) = (RegenClock::default(), 10u32);
    a.advance(&t, 180_000, &mut wa);
    assert_eq!(wa, 7, "3 分钟回 3 点");
    let (mut b, mut wb) = (RegenClock::default(), 10u32);
    for _ in 0..180 {
        b.advance(&t, 1_000, &mut wb);
    }
    assert_eq!(wb, 7, "每秒推进一次结果相同");
    let (mut c, mut wc) = (RegenClock::default(), 10u32);
    assert_eq!(c.advance(&t, 59_999, &mut wc), 0);
    assert_eq!(c.advance(&t, 1, &mut wc), 1);
    // 磨损只有 1 点时不会减成负数，也不积攒
    let (mut d, mut wd) = (RegenClock::default(), 1u32);
    assert_eq!(d.advance(&t, 600_000, &mut wd), 1);
    assert_eq!(wd, 0);
    assert_eq!(d.advance(&[], 60_000, &mut wd), 0);
    let e = entry("base:trait_regen");
    assert_eq!(
        (
            e["fields"]["interval_s"].as_u64(),
            e["fields"]["restore"].as_u64()
        ),
        (Some(60), Some(1))
    );
}

#[test]
fn keen_adds_two_attack_to_a_sword() {
    assert_eq!(Weapon::Sword.shape(), Shape::Sword);
    assert_eq!(attack_with(5, &[Trait::Keen]), 7);
    assert_eq!(attack_with(5, &[Trait::Tough]), 5);
    let table = builtin().unwrap();
    // 燧石刃的锋利经材料表映射为锋利特性
    assert_eq!(traits_of(&table, "flint"), vec![Trait::Keen]);
    assert_eq!(entry("base:trait_keen")["fields"]["attack_bonus"], 2);
    let e = entry("base:tool_sword");
    assert_eq!(e["fields"]["tier_max"], 5);
    assert!(e["fields"]["base_damage"].is_null(), "基础伤害未给，不编");
}

#[test]
fn spear_reaches_more_than_half_a_block_further() {
    assert_eq!(Weapon::Spear.shape(), Shape::Spear);
    assert!(Weapon::Spear.reach_ok(501));
    assert!(!Weapon::Spear.reach_ok(500));
    assert!(Weapon::Sword.reach_ok(0));
    assert!(!Weapon::Sword.reach_ok(600));
    assert_eq!(
        entry("base:tool_spear")["fields"]["extra_reach"],
        "more_than_half_block"
    );
}

#[test]
fn training_dummy_reports_each_hit_and_damage_per_second_without_dying() {
    let mut d = TrainingDummy::default();
    assert_eq!(d.last_hit(), None);
    d.hit(0, 5);
    d.hit(400, 7);
    d.hit(900, 6);
    assert_eq!(d.last_hit(), Some(6));
    assert_eq!(d.damage_per_second(900), 18);
    // 1000 毫秒时最早的一击（0 毫秒）已出窗口
    assert_eq!(d.damage_per_second(1_000), 13);
    assert_eq!(d.damage_per_second(2_000), 0);
    assert_eq!(d.total_damage(), 18, "木桩不掉血，累计只用于比较");
    let e = entry("base:training_dummy");
    assert_eq!(e["kind"], "block");
    assert_eq!(e["tier"], 0);
    assert_eq!(e["fields"]["takes_damage"], false);
    assert_eq!(e["fields"]["retaliates"], false);
}

#[test]
fn tough_spend_n_matches_repeated_spend() {
    // 坚韧：每第 4 次不扣。从第 0 次起连记 10 次，第 4、8 次免扣，共扣 8。
    let tough = [Trait::Tough];
    let mut c = ToughCounter::default();
    assert_eq!(c.spend_n(&tough, 10), 8);
    assert_eq!(c.uses(), 10);
    // 再记 2 次：第 11、12 次，第 12 次免扣，扣 1。
    assert_eq!(c.spend_n(&tough, 2), 1);
    assert_eq!(ToughCounter::from_uses(c.uses()), c);
    // 没有坚韧特性：原样扣、不计数。
    let mut plain = ToughCounter::default();
    assert_eq!(plain.spend_n(&[], 7), 7);
    assert_eq!(plain.uses(), 0);
}
