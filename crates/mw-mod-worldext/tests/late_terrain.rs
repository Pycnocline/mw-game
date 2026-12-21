//! 后期地形阶段只进扩展档的本土区域；旧档本土与其他区域的生成保持不变。

use mw_mod_worldext::{Generators, EXTENDED, LEGACY};
use mw_world::{BlockRegistry, ChunkPos};

const SEED: i64 = 9;

#[test]
fn only_the_extended_home_region_gets_the_late_stages() {
    let gen = Generators::for_host(SEED, None, &[]).unwrap();
    let names = |v, r: &str| gen.region(v, r).unwrap().stage_names();
    let home = names(EXTENDED, "home");
    // 洞穴石柱紧随熔岩（洞穴植物之前），地表后期阶段紧随洞穴植物。
    let at = |s: &str| home.iter().position(|n| *n == s).unwrap();
    assert_eq!(at("late-caves"), at("lava") + 1);
    assert_eq!(at("late-terrain"), at("cave-flora") + 1);
    assert!(at("late-caves") < at("ores") && at("late-terrain") < at("specialty"));
    assert!(!names(LEGACY, "home").contains(&"late-terrain"));
    for other in ["near", "far", "deep", "reef", "belt"] {
        let list = names(EXTENDED, other);
        assert!(
            !list.contains(&"late-terrain") && !list.contains(&"late-caves"),
            "{other}"
        );
    }
}

#[test]
fn late_blocks_are_appended_after_every_existing_block() {
    let plain = Generators::new(SEED).unwrap();
    let id = |g: &Generators, n: &str| g.blocks().lookup(&format!("base:{n}")).unwrap().0;
    // 后期方块排在全部旧额外方块之后：以字母序最后的旧额外方块 `ruin_stair` 为界。
    let last_old = ["ruin_stair", "reef_core_tundra", "clump_ore_d"]
        .iter()
        .map(|n| id(&plain, n))
        .max()
        .unwrap();
    for n in ["hardpan", "mud", "stalagmite", "landmark_arch"] {
        assert!(id(&plain, n) > last_old, "{n}");
    }
    // 地形部分连续 17 个，顺序同 late.rs 的名单：硬土层在前、石拱在末；其后追加放置方块。
    assert_eq!(id(&plain, "landmark_arch") - id(&plain, "hardpan"), 16);
    assert_eq!(id(&plain, "ruin_archive"), id(&plain, "landmark_arch") + 1);
}

#[test]
fn extended_home_generates_the_new_blocks_and_stays_repeatable() {
    let gen = Generators::new(SEED).unwrap();
    let late: Vec<u32> = [
        "crag_rock",
        "stalagmite",
        "stalactite",
        "stone_banded",
        "flora_water_lily",
    ]
    .iter()
    .map(|n| gen.blocks().lookup(&format!("base:{n}")).unwrap().0)
    .collect();
    let mut seen = [0usize; 5];
    for cy in 0..6 {
        for cz in -5..5 {
            for cx in -5..5 {
                let pos = ChunkPos::new(cx, cy, cz);
                let a = gen.load_or_generate(EXTENDED, "home", pos, None).unwrap();
                assert_eq!(
                    a,
                    gen.load_or_generate(EXTENDED, "home", pos, None).unwrap()
                );
                let old = gen.load_or_generate(LEGACY, "home", pos, None).unwrap();
                assert!(
                    old.iter().all(|(_, b)| !late.contains(&b.0)),
                    "旧档不出后期方块"
                );
                for (_, b) in a.iter() {
                    if let Some(i) = late.iter().position(|&l| l == b.0) {
                        seen[i] += 1;
                    }
                }
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}
