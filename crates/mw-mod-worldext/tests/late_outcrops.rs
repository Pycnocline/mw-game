//! 露头方块经 `Generators` 真正写进区块：浮礁岛每个晶石/熔渣岛恰好 2 个，陆地各区域出现对应露头。
//! 岛数由 `island_in_cell` 逐单元数出（规则的期望另见固件比对测试）。

use mw_mod_worldext::{Generators, EXTENDED};
use mw_ruins::{island_in_cell, SeededRolls, Theme};
use mw_world::{BlockRegistry, ChunkPos};
use std::collections::BTreeMap;

const SEED: i64 = 42;

fn count(
    gen: &Generators,
    region: &str,
    xs: std::ops::Range<i32>,
    ys: std::ops::Range<i32>,
) -> BTreeMap<String, usize> {
    let wanted: BTreeMap<u32, String> = gen
        .blocks()
        .lookup("base:outcrop_generic")
        .into_iter()
        .map(|b| (b.0, "outcrop_generic".to_string()))
        .chain(
            [
                "titanium",
                "tungsten",
                "iridium",
                "reef_crystal",
                "reef_slag",
                "iron",
                "copper",
                "coal",
                "tin",
                "silver",
            ]
            .map(|n| {
                let id = gen.blocks().lookup(&format!("base:outcrop_{n}")).unwrap().0;
                (id, format!("outcrop_{n}"))
            }),
        )
        .collect();
    let mut out = BTreeMap::new();
    for cz in xs.clone() {
        for cx in xs.clone() {
            for cy in ys.clone() {
                let c = gen
                    .load_or_generate(EXTENDED, region, ChunkPos::new(cx, cy, cz), None)
                    .unwrap();
                // 调色板可能保留旧方块。只排除绝不含目标的区块，其余仍逐格计数。
                if !c.palette().iter().any(|id| wanted.contains_key(&id.0)) {
                    continue;
                }
                for (_, b) in c.iter() {
                    if let Some(n) = wanted.get(&b.0) {
                        *out.entry(n.clone()).or_default() += 1;
                    }
                }
            }
        }
    }
    out
}

#[test]
fn every_crystal_or_slag_island_has_exactly_two_outcrops() {
    let gen = Generators::new(SEED).unwrap();
    let rolls = SeededRolls { seed: SEED };
    let (mut crystal, mut slag) = (0, 0);
    for cz in -3..=2 {
        for cx in -3..=2 {
            match island_in_cell(&Default::default(), &rolls, cx, cz).map(|p| p.theme) {
                Some(Theme::Crystal) => crystal += 1,
                Some(Theme::Slag) => slag += 1,
                _ => {}
            }
        }
    }
    assert!(crystal > 0 && slag > 0, "{crystal} {slag}");
    let got = count(&gen, "reef", -20..20, 5..11);
    assert_eq!(got.get("outcrop_reef_crystal"), Some(&(2 * crystal)));
    assert_eq!(got.get("outcrop_reef_slag"), Some(&(2 * slag)));
    assert_eq!(got.len(), 2);
}

#[test]
fn land_regions_show_their_own_outcrops() {
    let gen = Generators::new(SEED).unwrap();
    let has = |region: &str, name: &str| {
        count(&gen, region, -16..16, 3..6)
            .get(name)
            .copied()
            .unwrap_or(0)
            > 0
    };
    assert!(has("near", "outcrop_titanium"));
    assert!(has("far", "outcrop_tungsten"));
    assert!(has("deep", "outcrop_iridium"));
    assert!(has("home", "outcrop_iron") || has("home", "outcrop_copper"));
}
