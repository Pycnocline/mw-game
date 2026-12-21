//! 蓝图与投影玩法验收：读分片，驱动 `tools_blueprint_projection_later` 公开接口。
//! 期望值取自登记册说明列（16 张、90 度、三档、四列），其余由手工推导。

use mw_gear::tools_blueprint_projection_later::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-blueprint-projection-later/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    let s = shard();
    let found = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    found.unwrap().clone()
}

/// 世界：一个小表，没有的位置是空气。
fn world(items: &[([i32; 3], &str, u8)]) -> impl Fn([i32; 3]) -> Option<(String, u8)> {
    let m: BTreeMap<[i32; 3], (String, u8)> = items
        .iter()
        .map(|(p, b, f)| (*p, (b.to_string(), *f)))
        .collect();
    move |p| m.get(&p).cloned()
}

/// 扫描 2x1x3 的样例：x 方向 2 格，z 方向 3 格。
fn sample() -> Blueprint {
    let w = world(&[
        ([0, 0, 0], "base:wall", 0),
        ([1, 0, 0], "base:press", 1),
        ([1, 0, 2], "base:wall", 0),
        ([0, 1, 0], "base:wall", 0),
    ]);
    Selection::from_markers([1, 1, 2], [0, 0, 0]).scan("样例", "甲", w)
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-blueprint-projection-later"]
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
    assert_eq!(want.len(), 10);
}

#[test]
fn data_matches_register_text() {
    assert_eq!(
        entry("base:blueprint_book")["fields"]["capacity"],
        BOOK_CAPACITY
    );
    assert_eq!(BOOK_CAPACITY, 16);
    assert_eq!(
        entry("base:ui_blueprint_transform")["fields"]["rotate_step_degrees"],
        90
    );
    assert_eq!(
        entry("base:blueprint_scanner")["fields"]["format_version"],
        FORMAT_VERSION
    );
    assert_eq!(
        entry("base:ui_blueprint_materials")["fields"]["columns"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        entry("base:ui_blueprint_layers")["fields"]["modes"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn scan_saves_selection_with_version_and_roundtrips() {
    let bp = sample();
    assert_eq!((bp.version, bp.size), (FORMAT_VERSION, [2, 2, 3]));
    assert_eq!(bp.palette, ["base:wall", "base:press"]);
    assert_eq!(bp.block_at([1, 0, 0]), Some("base:press"));
    assert_eq!(bp.block_at([0, 0, 1]), None);
    assert_eq!(Blueprint::from_text(&bp.to_text()), Ok(bp.clone()));
    let mut newer = bp;
    newer.version = FORMAT_VERSION + 1;
    assert_eq!(
        Blueprint::from_text(&newer.to_text()),
        Err(BlueprintError::NewerVersion(FORMAT_VERSION + 1))
    );
    assert!(Blueprint::from_text("{}").is_err());
}

#[test]
fn book_holds_16_switches_by_name_and_keeps_author() {
    let mut book = BlueprintBook::new();
    for i in 0..16 {
        let mut bp = sample();
        bp.name = format!("图{i}");
        book.save(bp, SaveMode::SaveAs).unwrap();
    }
    let mut extra = sample();
    extra.name = "第十七".into();
    assert_eq!(book.save(extra, SaveMode::Overwrite), Err(BookError::Full));
    assert_eq!(book.switch("图7").unwrap().name, "图7");
    assert_eq!(book.current().unwrap().name, "图7");
    assert_eq!(book.switch("无").err(), Some(BookError::NotFound));
    let shared = book.share("图7").unwrap();
    assert_eq!(shared.author, "甲");
    let mut dup = sample();
    dup.name = "图7".into();
    assert_eq!(
        book.save(dup.clone(), SaveMode::SaveAs),
        Err(BookError::NameTaken)
    );
    dup.author = "乙".into();
    book.save(dup, SaveMode::Overwrite).unwrap();
    assert_eq!(book.len(), 16);
}

#[test]
fn transform_rotates_mirrors_translates_and_turns_facing() {
    let bp = sample(); // 尺寸 [2,2,3]，press 在 [1,0,0] 朝东(1)
    let find = |v: &[Placed]| v.iter().find(|p| p.block == "base:press").cloned().unwrap();
    let id = Transform::default().project(&bp);
    assert_eq!((find(&id).pos, find(&id).facing), ([1, 0, 0], 1));
    // 顺时针 90 度：(x,z)->(sz-1-z, x) = (2,1)，朝向东->南
    let rot = Transform {
        quarter_turns: 1,
        ..Default::default()
    };
    assert_eq!(rot.out_size(bp.size), [3, 2, 2]);
    assert_eq!(
        (find(&rot.project(&bp)).pos, find(&rot.project(&bp)).facing),
        ([2, 0, 1], 2)
    );
    // 左右翻转：x=1 -> 0，朝向东->西
    let mir = Transform {
        mirror: true,
        ..Default::default()
    };
    assert_eq!(
        (find(&mir.project(&bp)).pos, find(&mir.project(&bp)).facing),
        ([0, 0, 0], 3)
    );
    // 平移
    let mv = Transform {
        offset: [10, 5, -2],
        ..Default::default()
    };
    assert_eq!(find(&mv.project(&bp)).pos, [11, 5, -2]);
    // 转四次回到原样
    let four = Transform {
        quarter_turns: 4,
        ..Default::default()
    };
    assert_eq!(four.project(&bp), id);
    assert_eq!(id.len(), 4);
}

#[test]
fn materials_show_four_columns_and_purchase_list() {
    let proj = Transform::default().project(&sample()); // 3 个 wall，1 个 press
    let placed = world(&[([0, 0, 0], "base:wall", 0), ([1, 0, 0], "base:wall", 0)]);
    let at = |p| placed(p).map(|(b, _)| b);
    let pack = BTreeMap::from([("base:wall".to_owned(), 1)]);
    let house = BTreeMap::from([("base:press".to_owned(), 0)]);
    let rows = material_rows(&proj, at, &pack, &house);
    assert_eq!(
        rows[0],
        MaterialRow {
            block: "base:press".into(),
            need: 1,
            placed: 0,
            in_backpack: 0,
            in_warehouse: 0
        }
    );
    assert_eq!(
        rows[1],
        MaterialRow {
            block: "base:wall".into(),
            need: 3,
            placed: 1,
            in_backpack: 1,
            in_warehouse: 0
        }
    );
    // press 缺 1；wall 3-1-1 = 1
    assert_eq!(
        purchase_list(&rows),
        vec![("base:press".to_owned(), 1), ("base:wall".to_owned(), 1)]
    );
    // 缺口汇总：press 放错(wall)，wall 缺 2 个，一个放对
    let gap = shortfall(&proj, |p| placed(p).map(|(b, _)| b));
    assert_eq!(
        gap,
        BTreeMap::from([("base:press".to_owned(), 1), ("base:wall".to_owned(), 2)])
    );
}

#[test]
fn layers_cycle_modes_and_clamp_layer() {
    let mut v = ViewState::new(2);
    assert_eq!(v.mode, LayerMode::All);
    assert!(v.shows(1, CellStatus::Correct));
    v.mode = v.mode.next();
    assert_eq!(v.mode, LayerMode::CurrentLayer);
    assert!(v.shows(0, CellStatus::Correct) && !v.shows(1, CellStatus::Missing));
    v.move_layer(1);
    v.move_layer(5);
    assert_eq!(v.layer, 1);
    v.move_layer(-9);
    assert_eq!(v.layer, 0);
    v.mode = v.mode.next();
    assert_eq!(v.mode, LayerMode::ErrorsOnly);
    assert!(!v.shows(0, CellStatus::Correct) && v.shows(0, CellStatus::Wrong));
    assert_eq!(v.mode.next(), LayerMode::All);
    assert_eq!(status_of("a", None), CellStatus::Missing);
    assert_eq!(status_of("a", Some("b")), CellStatus::Wrong);
}

#[test]
fn unload_keeps_record_and_display_is_local() {
    let mut slot = ProjectionSlot::default();
    let t = Transform {
        quarter_turns: 1,
        mirror: true,
        offset: [3, 4, 5],
    };
    slot.load("样例", t);
    slot.unload();
    assert!(slot.loaded().is_none());
    let back = slot.reload().unwrap();
    assert_eq!((back.name.as_str(), back.transform), ("样例", t));
    let mut d = Display::default();
    d.set_opacity(250);
    assert_eq!(
        (d.visible, d.opacity, d.highlight_missing),
        (true, 100, true)
    );
    let m = ProjectionMarker {
        pos: [1, 2, 3],
        shared: true,
        view: ViewState::new(3),
    };
    assert!(m.shared);
}
