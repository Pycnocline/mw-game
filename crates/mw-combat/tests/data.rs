use mw_combat::*;
use serde_json::{json, Value};

#[test]
fn one_observable_ability_and_no_unknown_fields() {
    let t = MobTable::from_json(MOBS_JSON).unwrap();
    assert_eq!(t.kinds.len(), 6);
    assert_eq!(t.guard_links.len(), 3);
    assert_eq!(t.kinds.iter().map(|k| k.variants.len()).sum::<usize>(), 18);
    assert!(t.kinds.iter().all(|k| k.variants.len() == 3));
    assert!(can_spawn_hostile(3));
    assert!(!can_spawn_hostile(4));
    assert_eq!(t.kind("base:mob_glider").unwrap().tier, 3);
    let raw: Value = serde_json::from_str(MOBS_JSON).unwrap();
    let mut altered = raw.clone();
    altered["kinds"][0]["variants"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"other","ability":"dash"}));
    assert!(MobTable::from_json(&altered.to_string()).is_err());
    for field in ["steals", "breaks_blocks", "second_ability"] {
        let mut altered = raw.clone();
        altered["kinds"][0]["variants"][0][field] = json!(true);
        assert!(MobTable::from_json(&altered.to_string()).is_err());
    }
    let mut altered = raw.clone();
    altered["kinds"][0]["variants"][0]["ability"] = json!(["dash", "pack"]);
    assert!(MobTable::from_json(&altered.to_string()).is_err());
}

#[test]
fn combat_cannot_be_the_only_progression_source() {
    let mut drops = MobTable::from_json(MOBS_JSON).unwrap().drops;
    assert_eq!(drops.len(), 6);
    assert!(check_drops(&drops).is_empty());
    let item = "base:chitin";
    let required = [item, "base:other"];
    assert!(check_mainline(&required, &drops).is_empty());
    drops
        .iter_mut()
        .find(|r| r.item == item)
        .unwrap()
        .noncombat
        .clear();
    assert_eq!(
        check_drops(&drops),
        [DataError::MissingAlternative(item.into())]
    );
    assert_eq!(
        check_mainline(&required, &drops),
        [DataError::MainlineOnly(item.into())]
    );
}
