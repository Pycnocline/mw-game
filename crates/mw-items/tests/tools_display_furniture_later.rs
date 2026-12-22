//! 展示与家具玩法验收：读分片，驱动 `tools_display_furniture_later` 公开接口。
//! 期望值取自说明列（4 格、4 件、I2、8 色、5 种边框）。

use mw_items::tools_display_furniture_later::*;
use mw_items::{ItemRegistry, ItemStack};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-display-furniture-later/shard.json");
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
        r#"{"items":[
        {"key":"pick","name":"Pick","category":"tool","max_stack":1},
        {"key":"axe","name":"Axe","category":"tool","max_stack":1},
        {"key":"ore","name":"Ore","category":"material"},
        {"key":"plank","name":"Plank","category":"material"}]}"#,
    )
    .unwrap()
}

fn st(r: &ItemRegistry, k: &str, n: u32) -> ItemStack {
    ItemStack::new(r.id(k).unwrap(), n)
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-display-furniture-later"]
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
    assert_eq!(want.len(), 17);
}

#[test]
fn display_rack_has_four_slots_and_logistics_extracts_in_order() {
    let r = reg();
    assert_eq!(entry("base:display_rack")["fields"]["slots"], RACK_SLOTS);
    let mut rack = DisplayRack::new();
    assert_eq!(rack.slots().len(), 4);
    assert!(rack.put(&r, st(&r, "pick", 1)).is_none());
    assert!(rack.logistics_insert(&r, st(&r, "ore", 70)).is_none());
    // 64 + 6 占两格，pick 占一格，共 3 格；再放 200 个 plank 只能放下剩余 1 格
    let left = rack.put(&r, st(&r, "plank", 200)).unwrap();
    assert_eq!(left.count, 136);
    assert_eq!(
        rack.logistics_extract(1).unwrap().item,
        r.id("pick").unwrap()
    );
    assert_eq!(rack.logistics_extract(10).unwrap().count, 10);
    assert_eq!(rack.take(9, 1), None);
    assert_eq!(
        entry("base:display_rack")["fields"]["logistics_extract"],
        true
    );
}

#[test]
fn tool_rack_quick_swap() {
    let r = reg();
    let mut rack = ToolRack::new();
    let pick = st(&r, "pick", 1);
    let axe = st(&r, "axe", 1);
    assert_eq!(rack.slots().len(), 4);
    assert_eq!(rack.click(&r, 0, Some(pick)), RackClick::Hung);
    assert_eq!(rack.click(&r, 0, Some(axe)), RackClick::Swapped(pick));
    assert_eq!(rack.click(&r, 0, None), RackClick::Taken(axe));
    assert_eq!(rack.click(&r, 0, None), RackClick::Nothing);
    // 非工具挂不上；越界无效
    assert_eq!(
        rack.click(&r, 1, Some(st(&r, "ore", 3))),
        RackClick::Nothing
    );
    assert_eq!(rack.click(&r, 4, Some(pick)), RackClick::Nothing);
    for i in 0..4 {
        assert_eq!(rack.click(&r, i, Some(pick)), RackClick::Hung);
    }
    assert_eq!(
        entry("base:tool_rack")["fields"]["logistics_extract"],
        false
    );
}

#[test]
fn notice_board_text_and_i2_binding() {
    let mut nb = NoticeBoard::new();
    nb.set_text("A\nB\nC");
    assert_eq!(nb.lines().len(), 3);
    assert_eq!(nb.bind(7, 1), Err(BindError::TierTooLow));
    assert_eq!(nb.bound(), None);
    assert_eq!(nb.bind(7, 2), Ok(()));
    assert_eq!(nb.bound(), Some(7));
    let s = StatusSummary {
        name: "Press".into(),
        fields: [("state".to_string(), "run".to_string())].into(),
    };
    assert_eq!(nb.render(Some(&s)), ["A", "B", "C", "Press", "state: run"]);
    nb.unbind();
    assert_eq!(nb.render(Some(&s)).len(), 3);
    assert_eq!(BIND_MIN_TIER, 2);
    assert_eq!(
        entry("base:notice_board")["fields"]["bind_device"]["min_tier"],
        "I2"
    );
}

#[test]
fn decor_carpets_chair_frames() {
    assert_eq!(Color8::ALL.len(), 8);
    for c in Color8::ALL {
        assert_eq!(Color8::from_carpet_key(c.carpet_key()), Some(c));
        assert_eq!(entry(c.carpet_key())["fields"]["collision"], false);
    }
    let solid = CARPET_SOLID;
    assert!(!std::hint::black_box(solid));
    let (seat, spawn) = sit((1, 2, 3), (9, 9, 9));
    assert_eq!((seat.cell, spawn), ((1, 2, 3), (9, 9, 9)));

    let r = reg();
    let mut f = ItemFrame::default();
    assert_eq!(f.rotate(), 0);
    f.place(st(&r, "pick", 5)).unwrap();
    assert_eq!(f.item().unwrap().count, 1);
    assert!(f.place(st(&r, "axe", 1)).is_err());
    assert_eq!(
        (f.rotate(), f.rotate(), f.rotate(), f.rotate()),
        (1, 2, 3, 0)
    );
    assert_eq!(entry("base:display_frame")["provisional"], true);

    let mut stand = ArmorStand::default();
    let mut worn: Outfit = [None; STAND_SLOTS];
    worn[0] = Some(st(&r, "pick", 1));
    stand.swap_all(&mut worn);
    assert!(worn.iter().all(Option::is_none));
    assert!(stand.outfit()[0].is_some());

    assert!(PictureFrame::new(4, Mount::Standing, Picture::Map(3)).is_some());
    assert!(PictureFrame::new(5, Mount::Wall, Picture::Pattern(1)).is_none());
    assert_eq!(BORDER_STYLES, 5);
}

#[test]
fn map_frame_follows_exploration_and_tiles_wall() {
    let mut m = MapFrame::default();
    assert!(!m.sync(1));
    m.hang(42, 1);
    assert!(!m.sync(1));
    assert!(m.sync(5));
    assert_eq!((m.map(), m.shown_version()), (Some(42), 5));
    assert_eq!(m.unhang(), Some(42));
    assert!(!m.sync(9));
    assert_eq!(entry("base:map_frame")["tier"], 1);
    assert_eq!(mosaic_region((-64, 0), 128, 0, 0), (-64, 0, 64, 128));
    assert_eq!(mosaic_region((-64, 0), 128, 1, 2), (64, 256, 192, 384));
}
