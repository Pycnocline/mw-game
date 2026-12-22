//! 开合件的盒子与默认资源包逐一对上；关着的薄门旁边能站人。

use super::*;

/// 包里的坐标以 1/16 格为单位，可带一位 0.5。
fn units(v: &serde_json::Value) -> [u8; 3] {
    std::array::from_fn(|i| (v[i].as_f64().unwrap() * 2.0) as u8)
}

#[test]
fn door_boxes_match_the_default_pack() {
    let text = include_str!("../../../../assets/packs/default/blocks.json");
    let pack: serde_json::Value = serde_json::from_str(text).unwrap();
    let mut seen = 0;
    for name in mw_mod_blocks::OPENABLES
        .iter()
        .flat_map(|o| [format!("base:{}", o.key), mw_mod_blocks::open_name(o.key)])
    {
        let Some(boxes) = mw_mod_blocks::door_boxes(&name) else {
            assert!(name.starts_with("base:curtain"), "{name}");
            continue;
        };
        let want: Vec<Aabb> = pack["blocks"][name.as_str()]["parts"]["boxes"]
            .as_array()
            .unwrap_or_else(|| panic!("{name}"))
            .iter()
            .map(|b| Aabb::new(units(&b["from"]), units(&b["to"])))
            .collect();
        assert_eq!(boxes, want, "{name}");
        seen += 1;
    }
    // 十一种开合件去掉布帘，开关各一。
    assert_eq!(seen, 20);
}

#[test]
fn closed_doors_are_thin_and_open_ones_are_passable() {
    let items = mw_sandbox::builtin().unwrap().0;
    let names: Vec<String> = ["base:air", "base:door_wood", "base:door_wood_open"]
        .map(String::from)
        .into();
    let t = BlockTable::build(&names, &items).unwrap();
    assert_eq!(
        t.collision_boxes(BlockId(1))[0],
        Aabb::new([0, 0, 0], [32, 32, 6])
    );
    assert!(!t.passable(BlockId(1)) && t.passable(BlockId(2)));
    assert_eq!(
        t.sight_boxes(BlockId(2))[0],
        Aabb::new([0, 0, 0], [6, 32, 32])
    );
}
