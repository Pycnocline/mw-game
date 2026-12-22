//! 放置规则（#1669）用到的方块：`Generators` 自带名单与世界扩展包的方块顺序、名称一致。
//! 期望名单由 Issue 的缺口表与各分片 shard.json 的 block 条目手抄得出，不取自实现。

#![cfg(feature = "worldext")]

use mw_content::shard_extra::extra_blocks;
use mw_content::shard_items::WORLDEXT_GROUPS;
use mw_mod_worldext::Generators;
use mw_world::BlockRegistry;

/// 追加在地形方块之后的放置方块，顺序即登记顺序。
// 钨露头是远外域矿床的一部分，已随地形方块登记，不在这张表里。
const PLACEMENT: [&str; 19] = [
    "ruin_archive",
    "ruin_archive_far",
    "ruin_archive_deep",
    "outcrop_titanium",
    "outcrop_iridium",
    "outcrop_reef_crystal",
    "outcrop_reef_slag",
    "outcrop_generic",
    "outcrop_iron",
    "outcrop_copper",
    "outcrop_coal",
    "outcrop_tin",
    "outcrop_zinc",
    "outcrop_nickel",
    "outcrop_sulfur",
    "outcrop_quartz",
    "outcrop_gold",
    "outcrop_lead",
    "outcrop_silver",
];

fn id(g: &Generators, name: &str) -> u32 {
    g.blocks()
        .lookup(&format!("base:{name}"))
        .unwrap_or_else(|| panic!("缺方块 {name}"))
        .0
}

#[test]
fn placement_blocks_follow_the_terrain_blocks_in_order() {
    let g = Generators::new(5).unwrap();
    let first = id(&g, "landmark_arch") + 1;
    for (i, n) in PLACEMENT.iter().enumerate() {
        assert_eq!(id(&g, n), first + i as u32, "{n}");
    }
}

#[test]
fn generators_and_the_worldext_pack_agree_on_names_and_order() {
    let g = Generators::new(5).unwrap();
    let pack: Vec<String> = extra_blocks(WORLDEXT_GROUPS)
        .unwrap()
        .into_iter()
        .map(|b| b.id)
        .collect();
    // 追加的放置方块里凡包也登记了的，相对先后与包表一致（地形部分按分组各自排序，不在此比）。
    let shared: Vec<(&String, u32)> = pack
        .iter()
        .filter(|n| PLACEMENT.iter().any(|p| **n == format!("base:{p}")))
        .filter_map(|n| g.blocks().lookup(n).map(|b| (n, b.0)))
        .collect();
    assert_eq!(shared.len(), 6);
    assert!(
        shared.windows(2).all(|w| w[0].1 < w[1].1),
        "共有方块顺序不一致"
    );
    // 放置规则要写的包内方块必须两边都有：暗门、两种远域档案、五个外域露头。
    for n in [
        "ruin_hidden_door",
        "ruin_archive_far",
        "ruin_archive_deep",
        "outcrop_titanium",
        "outcrop_tungsten",
        "outcrop_iridium",
        "outcrop_reef_crystal",
        "outcrop_reef_slag",
    ] {
        let full = format!("base:{n}");
        assert!(pack.contains(&full), "包缺 {n}");
        assert!(g.blocks().lookup(&full).is_some(), "Generators 缺 {n}");
    }
}
