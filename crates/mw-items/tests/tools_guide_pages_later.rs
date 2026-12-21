//! 指南页玩法验收：读分片，驱动 `tools_guide_pages_later` 公开接口。
//! 期望值取自说明列，摘要与顺序手工推导。

use mw_items::recipe::{Kind, Recipe};
use mw_items::tools_guide_pages_later::*;
use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-guide-pages-later/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    let s = shard();
    s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

fn page(id: &str, class: PageClass, section: &str, title: &str, body: &str) -> Page {
    Page {
        id: id.into(),
        class,
        section: section.into(),
        title: title.into(),
        body: body.into(),
    }
}

fn pages() -> Vec<Page> {
    vec![
        page(
            "p1",
            PageClass::Machines,
            "设备",
            "熔炉",
            "把矿石放进熔炉，加热后得到锭。",
        ),
        page(
            "p2",
            PageClass::Items,
            "物品",
            "锭",
            "锭由熔炉加热矿石得到。",
        ),
        page("p3", PageClass::Tools, "工具", "镐", "镐用来挖矿石。"),
    ]
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-guide-pages-later"]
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
    assert_eq!(want.len(), 18);
    for c in PageClass::ALL {
        assert!(want.contains(c.id()));
        assert_eq!(
            entry(c.id())["fields"]["open_by_default"],
            c.open_by_default()
        );
    }
    for w in [
        WidgetKind::Item,
        WidgetKind::Recipe,
        WidgetKind::Structure,
        WidgetKind::OrderSample,
    ] {
        assert!(want.contains(w.id()));
    }
    assert_eq!(entry("base:guide_book")["tier"], 0);
}

#[test]
fn search_finds_all_terms_with_summary_and_section() {
    let hits = search(&pages(), "熔炉 矿石", 3);
    let ids: Vec<&str> = hits.iter().map(|h| h.page.as_str()).collect();
    // p1 标题含“熔炉”，排第一；p2 其次；p3 不含“熔炉”。
    assert_eq!(ids, ["p1", "p2"]);
    assert_eq!(hits[0].section, "设备");
    // 最早命中词“矿石”在正文第 1 个字符，窗口为 0..5，右侧被截断。
    assert_eq!(hits[0].summary, "把矿石放进…");
    assert!(search(&pages(), "  ", 3).is_empty());
    assert!(search(&pages(), "不存在", 3).is_empty());
}

#[test]
fn search_ignores_unlock_and_case() {
    let mut ps = pages();
    ps.push(page(
        "p4",
        PageClass::Team,
        "队伍",
        "Chat",
        "Share WAYPOINT here",
    ));
    let hits = search(&ps, "waypoint", 100);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].summary, "Share WAYPOINT here");
    assert_eq!(search(&ps, "镐", 1)[0].page, "p3");
}

#[test]
fn history_back_and_bookmarks_round_trip() {
    let mut h = History::new(3);
    for p in ["a", "b", "b", "c", "d"] {
        h.visit(p);
    }
    assert_eq!(h.recent(), ["d", "c", "b"]);
    assert_eq!(h.back(), Some("c"));
    assert_eq!(h.back(), Some("b"));
    assert_eq!(h.back(), None);
    assert_eq!(h.current(), Some("b"));

    assert!(h.toggle_bookmark("x"));
    assert!(h.toggle_bookmark("b"));
    assert!(h.toggle_bookmark("y"));
    assert!(!h.toggle_bookmark("b"));
    assert_eq!(h.bookmarks(), ["x", "y"]);

    let text = h.to_save();
    assert!(text.contains(BOOKMARK_KEY));
    let back = History::from_save(&text, 3, |p| p != "y");
    assert_eq!(back.bookmarks(), ["x"]);
    assert_eq!(back.current(), None);
    assert!(History::from_save("坏文本", 3, |_| true)
        .bookmarks()
        .is_empty());
}

#[test]
fn scene_slider_and_rotation() {
    let note = |layer, text: &str| Note {
        layer,
        x: 0,
        z: 0,
        text: text.into(),
    };
    let s = Scene {
        layers: 4,
        notes: vec![note(0, "底"), note(2, "中"), note(3, "顶")],
    };
    assert_eq!(s.visible_notes(0).len(), 0);
    assert_eq!(s.visible_notes(3).len(), 2);
    assert_eq!(s.visible_notes(99).len(), 3);
    assert_eq!(s.clamp_slider(99), 4);
    assert_eq!(rotate_yaw(350, 20), 10);
    assert_eq!(rotate_yaw(10, -20), 350);
    assert_eq!(rotate_yaw(0, -720), 0);
}

#[test]
fn page_classes_unlock_on_first_item() {
    let mut u = GuideUnlocks::default();
    assert!(u.is_open(PageClass::Items) && !u.is_open(PageClass::Wear));
    assert!(!u.on_first_obtained(PageClass::Items));
    assert!(u.on_first_obtained(PageClass::Wear));
    assert!(!u.on_first_obtained(PageClass::Wear));
    assert!(u.is_open(PageClass::Wear) && !u.is_open(PageClass::Team));
    let back = GuideUnlocks::from_save(&u.to_save());
    assert_eq!(back, u);
    assert_eq!(GuideUnlocks::from_save("坏"), GuideUnlocks::default());
    let open: Vec<_> = PageClass::ALL
        .iter()
        .filter(|c| c.open_by_default())
        .collect();
    assert_eq!(open.len(), 5);
    assert_eq!(
        PageClass::from_id("base:guide_page_team"),
        Some(PageClass::Team)
    );
}

#[test]
fn unlinked_machines_warn() {
    let links = vec![
        vec!["m1".to_string()],
        vec!["m2".to_string(), "m1".to_string()],
    ];
    let ms: Vec<String> = ["m1", "m2", "m3", "m4"].map(String::from).to_vec();
    assert_eq!(unlinked_machines(&links, &ms), ["m3", "m4"]);
    assert!(unlinked_machines(&links, &ms[..2]).is_empty());
}

#[test]
fn widgets_read_game_data() {
    let items = ItemRegistry::from_json(
        r#"{"items":[{"key":"ore","name":"矿石","category":"material","max_stack":64},
        {"key":"ingot","name":"锭","category":"material"}]}"#,
    )
    .unwrap();
    let c = item_card(&items, "ore").unwrap();
    assert_eq!(
        (c.name.as_str(), c.max_stack),
        ("矿石", items.max_stack(items.id("ore").unwrap()))
    );
    assert!(item_card(&items, "none").is_none());

    let (ore, ingot) = (items.id("ore").unwrap(), items.id("ingot").unwrap());
    let mut recipes = RecipeRegistry::default();
    recipes
        .add(Recipe {
            id: "smelt".into(),
            station: "furnace".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(ore, 2)],
                time_ms: 3000,
                energy: 0,
            },
            output: ItemStack::new(ingot, 1),
        })
        .unwrap();
    let r = recipe_card(&items, &recipes, "smelt").unwrap();
    assert_eq!(r.inputs, [("ore".to_string(), 2)]);
    assert_eq!(r.output, ("ingot".to_string(), 1));
    assert_eq!((r.station.as_str(), r.time_ms), ("furnace", Some(3000)));
    assert!(recipe_card(&items, &recipes, "x").is_none());
}
