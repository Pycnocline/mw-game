//! 名字规则与默认资源包对得上，且点选判定与客户端一致。
use super::*;

#[test]
fn aligns_by_name_and_treats_unknown_blocks_as_solid_and_unbreakable() {
    let items = mw_sandbox::builtin().unwrap().0;
    let names: Vec<String> = ["base:air", "base:stone", "base:sand", "mod:strange"]
        .map(String::from)
        .into();
    let t = BlockTable::build(&names, &items).unwrap();
    assert_eq!(t.id("base:sand"), Some(BlockId(2)));
    assert!(!t.is_solid(BlockId(0)) && t.is_solid(BlockId(1)) && t.is_solid(BlockId(3)));
    let stone = t.spec(BlockId(1)).unwrap();
    assert_eq!(stone.drops, vec![("cobble".to_owned(), 1)]);
    assert!(stone.tool.is_some(), "stone needs a pickaxe");
    assert!(t.spec(BlockId(2)).unwrap().tool.is_none());
    assert!(t.spec(BlockId(3)).is_none());
}

#[test]
fn non_solid_visible_blocks_are_selectable_while_air_and_water_are_not() {
    let items = mw_sandbox::builtin().unwrap().0;
    let names: Vec<String> = [
        "base:air",
        "base:water",
        "base:stone",
        "base:grass_tuft",
        "base:lavender",
        "base:torch_floor",
        "base:sapling_oak",
        "base:sea_grass",
        "mod:strange",
    ]
    .map(String::from)
    .into();
    let t = BlockTable::build(&names, &items).unwrap();
    for name in ["base:air", "base:water"] {
        let id = t.id(name).unwrap();
        assert!(!t.is_selectable(id), "{name} should not be selectable");
    }
    for name in [
        "base:stone",
        "base:grass_tuft",
        "base:lavender",
        "base:torch_floor",
        "base:sapling_oak",
        "base:sea_grass",
        "mod:strange",
    ] {
        let id = t.id(name).unwrap();
        assert!(t.is_selectable(id), "{name} should be selectable");
    }
    for name in [
        "base:grass_tuft",
        "base:lavender",
        "base:torch_floor",
        "base:sapling_oak",
        "base:sea_grass",
    ] {
        let id = t.id(name).unwrap();
        assert!(!t.is_solid(id), "{name} should remain non-solid");
    }
}

/// 名字规则与默认资源包的连接件逐一对上，且遮挡核心不超过任何一个模型核心。
#[test]
fn conduit_rule_matches_the_default_pack() {
    let text = include_str!("../../../../assets/packs/default/blocks.json");
    let pack: serde_json::Value = serde_json::from_str(text).unwrap();
    let core = Aabb::new([11; 3], [21; 3]);
    for (name, block) in pack["blocks"].as_object().unwrap() {
        let connector = block["model"] == "connector";
        assert_eq!(unregistered_sight(name) == core, connector, "{name}");
        if connector {
            let p = &block["parts"]["params"];
            assert!(p["lo"].as_u64().unwrap() * 2 < 11, "{name}");
            assert!(p["hi"].as_u64().unwrap() * 2 > 21, "{name}");
        }
    }
}
