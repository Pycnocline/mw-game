//! 建来源表：把方块掉落、配方和砂床铸模各自翻成一条条做法。只在开局跑一次。

use crate::know::{How, Way};
use mw_items::{ItemRegistry, Kind, RecipeRegistry};
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

/// 平均要花多久才找到并挖下一块这种方块，秒。只用来比较做法，按地形里的稀疏程度粗估。
fn dig_secs(name: &str) -> f64 {
    match name.trim_start_matches("base:") {
        "stone" | "dirt" | "grass" | "deep_stone" => 2.0,
        "sand" | "gravel" | "clay" => 5.0,
        n if n.starts_with("log") => 5.0,
        "grass_tuft" | "tall_grass" | "fern" | "dry_tuft" | "snow_tuft" => 3.0,
        "ore_coal" | "ore_copper" | "ore_iron" => 10.0,
        n if n.starts_with("ore_") => 18.0,
        _ => 60.0,
    }
}

/// 自然长出来的方块。别的方块只能先摆下再挖，不算来源。
fn is_wild(name: &str) -> bool {
    const WILD: [&str; 20] = [
        "stone",
        "dirt",
        "grass",
        "sand",
        "red_sand",
        "gravel",
        "clay",
        "snow",
        "deep_stone",
        "limestone",
        "sandstone",
        "shrub",
        "grass_tuft",
        "tall_grass",
        "fern",
        "dry_tuft",
        "snow_tuft",
        "reed",
        "cattail",
        "lavender",
    ];
    let n = name.trim_start_matches("base:");
    let log = n == "log"
        || ["birch", "pine", "redwood", "steam"]
            .iter()
            .any(|k| n == format!("log_{k}"));
    let ore = n.starts_with("ore_") && !n.starts_with("ore_root");
    WILD.contains(&n) || log || ore || n.starts_with("bloom_")
}

pub(crate) fn dig_ways(
    game: &VoxelGame,
    items: &ItemRegistry,
    ways: &mut BTreeMap<String, Vec<Way>>,
) {
    let blocks = game.registry();
    for i in 0..blocks.len() {
        let id = BlockId(i as u32);
        let Some(def) = blocks.def(id).filter(|d| is_wild(&d.name)) else {
            continue;
        };
        let Some(item) = game.bindings().drop_of(id) else {
            continue;
        };
        let need = blocks.harvest(id).filter(|r| r.min_tier > 0);
        ways.entry(items.get(item).key.clone())
            .or_default()
            .push(Way {
                how: How::Dig(id, need.map(|r| (r.kind, r.min_tier))),
                inputs: Vec::new(),
                out: 1,
                secs: dig_secs(&def.name),
            });
    }
}

pub(crate) fn recipe_ways(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    ways: &mut BTreeMap<String, Vec<Way>>,
) {
    for r in recipes.all() {
        let (how, secs) = match (&r.kind, r.station.as_str()) {
            (Kind::Process { time_ms, .. }, "furnace") => {
                (How::Smelt(r.id.clone()), f64::from(*time_ms) / 1000.0)
            }
            (Kind::Process { time_ms, .. }, s) => (
                How::Machine(s.to_owned(), r.id.clone()),
                f64::from(*time_ms) / 1000.0,
            ),
            _ => (How::Grid(r.id.clone()), 1.0),
        };
        ways.entry(items.get(r.output.item).key.clone())
            .or_default()
            .push(Way {
                how,
                inputs: r
                    .ingredients()
                    .iter()
                    .map(|s| (items.get(s.item).key.clone(), s.count))
                    .collect(),
                out: r.output.count,
                secs,
            });
    }
}

/// 一炉同时出整套铸件；这里按其中一种记账，别的算白得。
pub(crate) fn cast_ways(ways: &mut BTreeMap<String, Vec<Way>>) {
    use mw_play::casting::rules::{COPPER, LAYOUTS, TIN};
    for (i, l) in LAYOUTS.iter().enumerate() {
        let tin = good_tin(i);
        let mut made: BTreeMap<&str, u32> = BTreeMap::new();
        for item in l.molds.iter().filter_map(|m| m.item) {
            *made.entry(item).or_default() += 1;
        }
        for (item, out) in made {
            ways.entry(item.to_owned()).or_default().push(Way {
                how: How::Cast(i),
                inputs: vec![(COPPER.to_owned(), l.copper), (TIN.to_owned(), tin)],
                out,
                secs: 30.0,
            });
        }
    }
}

/// 这套铸模成色合适的最少锡数。
pub fn good_tin(layout: usize) -> u32 {
    use mw_play::casting::rules::{tin_permille, LAYOUTS, MAX_TIN};
    let l = &LAYOUTS[layout];
    (1..=MAX_TIN)
        .find(|&t| (l.good.0..=l.good.1).contains(&tin_permille(l.copper, t)))
        .unwrap_or(MAX_TIN)
}
