//! 方块外观与染色后期组验收：读分片，驱动 `tools_block_variants_later_2` 公开接口。
//! 期望值取自说明列（5 种瓷砖外观、8 色、每次耗 1 点涂料、亮度 6 等）。

use mw_items::tools_block_variants_later_2::*;
use mw_items::{ItemRegistry, ItemStack};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-block-variants-later-2/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[{"key":"base:concrete","name":"c","category":"material"},
        {"key":"base:marble","name":"m","category":"material"}]}"#,
    )
    .unwrap()
}

fn stack(reg: &ItemRegistry, key: &str) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap(), 1)
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-block-variants-later-2"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 43);
}

#[test]
fn look_lists_match_plan_and_shard() {
    let keys = all_look_keys();
    assert_eq!(keys.len(), 31);
    assert_eq!(LookFamily::Ceramic.look_keys().len(), 5);
    assert_eq!(
        LookFamily::Ceramic.look_keys()[0],
        "base:look_ceramic_white"
    );
    for k in &keys {
        let e = entry(k);
        let fam = LookFamily::of_look(k).unwrap();
        assert_eq!(e["fields"]["base"], fam.base_key());
    }
    assert_eq!(LookFamily::of_look("base:look_stone_brick"), None);
    assert_eq!(LookFamily::Glass.look_keys(), ["base:look_glass_paneled"]);
}

#[test]
fn eight_tints_round_trip() {
    assert_eq!(Color8::ALL.len(), 8);
    for c in Color8::ALL {
        assert_eq!(Color8::from_key(c.key()), Some(c));
        assert_eq!(entry(c.key())["fields"]["orthogonal_to_look"], true);
    }
    assert_eq!(Color8::from_key("base:tint_pink"), None);
}

#[test]
fn brush_costs_one_paint_and_runs_on_same_kind() {
    assert_eq!(
        entry("base:brush_paint")["fields"]["paint_per_block"],
        PAINT_PER_BLOCK
    );
    let mut brush = PaintBrush { paint: 3 };
    let mut p = Paint::default();
    brush
        .paint_block("base:concrete", &mut p, Color8::Red)
        .unwrap();
    assert_eq!((brush.paint, p.tint), (2, Some(Color8::Red)));
    assert_eq!(
        brush.paint_block("base:stone", &mut p, Color8::Blue),
        Err(PaintError::NotTintable)
    );
    let mut row = [("base:brick", Paint::default()); 4];
    row[2].0 = "base:planks";
    let mut brush = PaintBrush { paint: 10 };
    assert_eq!(brush.paint_run(&mut row, Color8::Green), 2);
    assert_eq!(brush.paint, 8);
    assert_eq!(row[3].1.tint, None);
    let mut brush = PaintBrush { paint: 2 };
    let mut row = [("base:carpet_white", Paint::default()); 5];
    assert_eq!(brush.paint_run(&mut row, Color8::Black), 2);
    assert_eq!(
        brush.paint_block("base:planks", &mut p, Color8::Blue),
        Err(PaintError::OutOfPaint)
    );
}

#[test]
fn tint_is_kept_on_drop_and_stacks_split() {
    let r = reg();
    let base = stack(&r, "base:concrete");
    let red = Paint {
        tint: Some(Color8::Red),
        glow: 6,
    };
    let dropped = drop_stack(&r, base, red);
    assert_eq!(
        placed_paint(&r, dropped),
        Paint {
            tint: Some(Color8::Red),
            glow: 0
        }
    );
    assert_ne!(
        dropped,
        drop_stack(
            &r,
            base,
            Paint {
                tint: Some(Color8::Blue),
                glow: 0
            }
        )
    );
    assert_eq!(drop_stack(&r, base, Paint::default()), base);
    assert!(entry("base:tint_red")["fields"]["kept_on_drop"]
        .as_bool()
        .unwrap());
}

#[test]
fn glow_sets_six_without_colour_and_scraper_removes() {
    let f = entry("base:glow_brush")["fields"].clone();
    assert_eq!(f["glow_level"], GLOW_LEVEL);
    assert_eq!(f["adds_color"], false);
    let mut p = Paint {
        tint: Some(Color8::Purple),
        glow: 0,
    };
    apply_glow(&mut p);
    assert_eq!((p.glow, p.tint), (6, Some(Color8::Purple)));
    assert_eq!(p.light_level(0), 6);
    assert_eq!(p.light_level(10), 10);
    assert!(scrape_glow(&mut p));
    assert!(!scrape_glow(&mut p));
    assert_eq!(p.tint, Some(Color8::Purple));
}

#[test]
fn new_blocks_drop_base_block() {
    for id in ["base:metal_block", "base:marble"] {
        let e = entry(id);
        assert_eq!(e["tier"], 2);
        assert_eq!(e["fields"]["drops_base_block"], true);
    }
    assert!(!is_tintable("base:marble"));
    assert!(is_tintable("base:ceramic_tile"));
}
