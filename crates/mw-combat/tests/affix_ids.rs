//! 词缀标识来回一致；变体数不对的生物表被拒绝。
use mw_combat::{pick_affixes, Affix, MobTable, MOBS_JSON};

#[test]
fn every_affix_round_trips_through_its_id() {
    // 第一个词缀由 j1 决定，0..6 覆盖全部。
    for j1 in 0..6 {
        let a = pick_affixes(0, j1, 0)[0];
        assert!(a.id().starts_with("base:affix_"));
        assert_eq!(Affix::from_id(a.id()), Some(a));
    }
    assert_eq!(Affix::from_id("base:affix_blink"), None);
}

#[test]
fn a_mob_with_fewer_than_three_variants_is_rejected() {
    let mut table: serde_json::Value = serde_json::from_str(MOBS_JSON).unwrap();
    table["kinds"][0]["variants"].as_array_mut().unwrap().pop();
    assert!(MobTable::from_json(&table.to_string()).is_err());
}
