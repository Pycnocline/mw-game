use crate::*;

#[test]
fn exact_loot_and_archive_per_layer() {
    let p = sample();
    let stack = |item, count| LootStack { item, count };
    let motor = |n| stack("base:item_ruin_scrap_motor", n);
    let ore = stack("base:ore_titanium", 11);
    let loot = |k, c| chest_loot(&p, &FixedRolls(7), k, c, &LootCfg::default());
    assert_eq!(loot(1, 0), [motor(3), stack("base:ruin_archive", 1)]);
    assert_eq!(loot(2, 0), [motor(4), stack("base:ruin_archive", 1)]);
    assert_eq!(loot(3, 0), [motor(4), stack("base:ruin_archive_far", 1)]);
    assert_eq!(loot(4, 1), [motor(5), ore]);
    assert_eq!(
        loot(4, 0),
        [motor(5), ore, stack("base:ruin_archive_deep", 1)]
    );
    assert_eq!(loot(4, 1), loot(4, 1));
    assert!(loot(0, 0).is_empty() && loot(4, 2).is_empty());
}

#[test]
fn normal_sources() {
    let cfg = LootCfg::default();
    assert!(validate_loot(&cfg, &|_| true).is_empty());
    for item in ["gear", "motor", "board", "coil", "valve", "casing"] {
        let id = format!("base:item_ruin_scrap_{item}");
        assert_eq!(
            validate_loot(&cfg, &|i| i != id),
            [format!("无正常来源：{id}")]
        );
    }
    assert_eq!(
        validate_loot(&cfg, &|i| i != "base:ore_titanium"),
        ["无正常来源：base:ore_titanium"]
    );
    assert!(!validate_loot(&LootCfg { outer_ore: &[] }, &|_| true).is_empty());
}
