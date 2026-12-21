//! 敌对生物变种后期玩法验收：读分片，驱动 `tools_mob_variants_later` 与既有 `MobTable`。
//! 期望值取自 Issue 说明列（8 个特性、每生物只取 1 个、沙地与冰原替换外观与特性、
//! 掉落表不变、变种档位 t0 至 t2 等）并手工推导，不取自被测实现。

use mw_combat::tools_mob_variants_later::*;
use mw_combat::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "tools-mob-variants-later";

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entries() -> Vec<Value> {
    read(&format!("shards/{GROUP}/shard.json"))["entries"]
        .as_array()
        .unwrap()
        .clone()
}

fn entry(id: &str) -> Value {
    entries()
        .into_iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
}

fn table() -> MobTable {
    MobTable::from_json(MOBS_JSON).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let want: BTreeSet<String> = read("shard-plan.json")[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = entries()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 28);
    assert_eq!(want, have);
    assert_eq!(entries().len(), 28);
    assert!(entries().iter().all(|e| e["provisional"].is_null()));
}

#[test]
fn eight_traits_match_shard_and_stack_without_new_models() {
    let keys: Vec<_> = Trait::ALL.iter().map(|t| t.key()).collect();
    assert_eq!(
        keys,
        [
            "armored",
            "giant",
            "mini",
            "brood",
            "web",
            "toxic",
            "splitting",
            "quake"
        ]
    );
    assert_eq!(Trait::parse("base:variant_quake"), Some(Trait::Quake));
    assert_eq!(Trait::parse("poison"), None);
    for t in Trait::ALL {
        assert_eq!(Trait::parse(t.key()), Some(t));
        let e = entry(&t.id());
        assert_eq!(e["kind"], "data");
        assert_eq!(e["fields"]["key"], t.key());
        assert_eq!(e["fields"]["max_per_mob"], TRAITS_PER_MOB as u64);
        assert_eq!(e["fields"]["new_model"], false);
    }
    assert_eq!(TRAITS_PER_MOB, 1);
}

#[test]
fn each_hostile_mob_takes_only_one_trait_stacked_on_its_variants() {
    let t = table();
    assert_eq!(t.kinds.len(), 6);
    let mut board = TraitBoard::default();
    assert_eq!(board.assign(&t, "base:mob_crawler", Trait::Web), Ok(()));
    assert_eq!(
        board.assign(&t, "base:mob_crawler", Trait::Toxic),
        Err(AssignError::AlreadyHasTrait("base:mob_crawler".into()))
    );
    assert_eq!(
        board.assign(&t, "base:mob_boar", Trait::Giant),
        Err(AssignError::UnknownMob("base:mob_boar".into()))
    );
    assert_eq!(board.trait_of("base:mob_crawler"), Some(Trait::Web));
    // 特性叠在该生物的每个能力变种上，能力不变；没取特性的生物不受影响。
    for (v, a) in [
        ("base:mob_crawler_leap", Ability::Leap),
        ("base:mob_crawler_dash", Ability::Dash),
        ("base:mob_crawler_pack", Ability::Pack),
    ] {
        let s = board.spec(&t, v).unwrap();
        assert_eq!((s.ability, s.trait_), (a, Some(Trait::Web)));
        assert_eq!(s.drops_from, "base:mob_crawler");
    }
    let other = board.spec(&t, "base:mob_glider_ranged").unwrap();
    assert_eq!(other.trait_, None);
    assert_eq!(board.spec(&t, "base:mob_glider_fly"), None);
    // 六种生物各取一个特性，共 6 个。
    let mut full = TraitBoard::default();
    for (k, tr) in t.kinds.iter().zip(Trait::ALL) {
        assert_eq!(full.assign(&t, &k.id, tr), Ok(()));
    }
    assert_eq!(full.trait_of("base:mob_glider"), Some(Trait::Toxic));
}

#[test]
fn desert_and_frost_swap_look_and_trait_but_keep_drops() {
    assert_eq!(Biome::Desert.id(), "base:variant_biome_desert");
    assert_eq!(Biome::Frost.id(), "base:variant_biome_frost");
    for b in [Biome::Desert, Biome::Frost] {
        let e = entry(&b.id());
        assert_eq!(e["fields"]["key"], b.key());
        assert_eq!(e["fields"]["drop_table_changed"], false);
    }
    let t = table();
    let mut board = TraitBoard::default();
    board
        .assign(&t, "base:mob_wanderer", Trait::Armored)
        .unwrap();
    let base = board.spec(&t, "base:mob_wanderer_pack").unwrap();
    assert_eq!((base.biome, base.appearance.clone()), (None, None));
    let swapped = apply_biome(
        &base,
        &BiomeSwap {
            biome: Biome::Desert,
            appearance: "sand".into(),
            trait_: Some(Trait::Toxic),
        },
    );
    assert_eq!(swapped.biome, Some(Biome::Desert));
    assert_eq!(swapped.appearance.as_deref(), Some("sand"));
    assert_eq!(swapped.trait_, Some(Trait::Toxic));
    // 能力与掉落表不变。
    assert_eq!(swapped.ability, Ability::Pack);
    assert_eq!(swapped.drops_from, base.drops_from);
    // 没给特性时沿用原特性。
    let frost = apply_biome(
        &base,
        &BiomeSwap {
            biome: Biome::Frost,
            appearance: "ice".into(),
            trait_: None,
        },
    );
    assert_eq!(frost.trait_, Some(Trait::Armored));
    assert_eq!(frost.drops_from, "base:mob_wanderer");
}

#[test]
fn ability_variants_match_table_and_tier_ranges() {
    let t = table();
    // (生物, 起始档, 末档) 取自 Issue 档位列：t0–t2、t1–t3、t2–t4、t3–t5。
    let want = [
        ("base:mob_wanderer", 0u8, 2u8),
        ("base:mob_slinger", 1, 3),
        ("base:mob_crawler", 1, 3),
        ("base:mob_lurker", 2, 4),
        ("base:mob_burrower", 2, 4),
        ("base:mob_glider", 3, 5),
    ];
    let mut seen = 0;
    for (mob, lo, hi) in want {
        let kind = t.kind(mob).unwrap();
        assert_eq!(variant_tier_range(kind), (lo, hi), "{mob}");
        assert!(variant_in_region(kind, lo) && variant_in_region(kind, hi));
        assert!(!variant_in_region(kind, hi + 1));
        assert!(lo == 0 || !variant_in_region(kind, lo - 1));
        for v in &kind.variants {
            let e = entry(&v.id);
            assert_eq!(e["kind"], "entity");
            assert_eq!(e["tier"], u64::from(lo));
            assert_eq!(e["fields"]["tier_max"], u64::from(hi));
            assert_eq!(e["fields"]["base_mob"], mob);
            assert_eq!(e["fields"]["configured_by"], "region_biome");
            seen += 1;
        }
    }
    assert_eq!(seen, 18);
}

#[test]
fn shard_abilities_match_variant_names() {
    for kind in table().kinds {
        for v in kind.variants {
            let suffix = v.id.rsplit('_').next().unwrap();
            assert_eq!(entry(&v.id)["fields"]["ability"], suffix);
        }
    }
}
