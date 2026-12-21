//! 地面标线玩法验收：读分片，驱动 `tools_floor_markings_later` 公开接口。
//! 期望值取自说明列：每次耗 1 点涂料、8 色、粉笔两分钟褪去、刮刀不返还涂料。

use mw_items::tools_floor_markings_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-floor-markings-later/shard.json");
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

fn mark(decal: Decal) -> Mark {
    Mark {
        decal,
        color: Color::White,
        uv: false,
        rot: 0,
    }
}

const P: Pos = (0, 0, 0);

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let ids = |v: &Value| -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|e| e.as_str().unwrap().to_owned())
            .collect()
    };
    let want = ids(&plan["tools-floor-markings-later"]);
    let ents = shard()["entries"].clone();
    let have: BTreeSet<String> = ents
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 43);
}

#[test]
fn keys_match_shard_and_catalog_ids() {
    let decals = Decal::all();
    assert_eq!(decals.len(), 30);
    for d in &decals {
        assert_eq!(Decal::from_key(&d.key()), Some(*d));
        assert_eq!(entry(&d.key())["kind"], "data");
    }
    assert_eq!(Decal::from_key("base:decal_digit_10"), None);
    assert_eq!(Decal::Cross4.key(), "base:decal_cross4");
    for c in Color::ALL {
        assert_eq!(Color::from_paint_key(c.paint_key()), Some(c));
        assert_eq!(entry(c.paint_key())["tier"], 1);
    }
    assert_eq!(Color::ALL.len(), 8);
    assert_eq!(entry("base:paint_uv")["tier"], 2);
    assert_eq!(entry("base:chalk")["tier"], 0);
}

#[test]
fn spray_costs_one_paint_each() {
    assert_eq!(
        entry("base:spray_can")["fields"]["paint_per_use"],
        PAINT_PER_SPRAY
    );
    let mut c = Canvas::new(3);
    let mut paint = 2;
    c.spray(&mut paint, P, Face::Floor, mark(Decal::Arrow))
        .unwrap();
    assert_eq!(paint, 1);
    c.spray(&mut paint, (1, 0, 0), Face::Wall(2), mark(Decal::Digit(7)))
        .unwrap();
    assert_eq!(paint, 0);
    assert_eq!(
        c.spray(&mut paint, P, Face::Floor, mark(Decal::Line)),
        Err(SprayError::NoPaint)
    );
    assert_eq!(c.marks(P, Face::Floor).len(), 1);
}

#[test]
fn full_slots_reject_without_spending_paint() {
    let mut c = Canvas::new(1);
    let mut paint = 5;
    c.spray(&mut paint, P, Face::Floor, mark(Decal::Hazard))
        .unwrap();
    assert_eq!(
        c.spray(&mut paint, P, Face::Floor, mark(Decal::Lane)),
        Err(SprayError::SlotsFull)
    );
    assert_eq!(paint, 4);
}

#[test]
fn scraper_removes_without_refund() {
    assert_eq!(entry("base:scraper")["fields"]["refund_paint"], false);
    let mut c = Canvas::new(2);
    let mut paint = 3;
    c.spray(&mut paint, P, Face::Floor, mark(Decal::Dashed))
        .unwrap();
    c.spray(&mut paint, P, Face::Floor, mark(Decal::Edge))
        .unwrap();
    assert_eq!(c.scrape(P, Face::Floor).unwrap().decal, Decal::Edge);
    assert_eq!(paint, 1);
    assert_eq!(c.scrape(P, Face::Floor).unwrap().decal, Decal::Dashed);
    assert_eq!(c.scrape(P, Face::Floor), None);
    assert_eq!(paint, 1);
}

#[test]
fn chalk_fades_after_two_minutes_and_keeps_slots_and_paint() {
    assert_eq!(CHALK_LIFETIME_MS, 120_000);
    assert_eq!(entry("base:chalk")["fields"]["lifetime_ms"], 120_000);
    let mut c = Canvas::new(1);
    let mut paint = 1;
    c.spray(&mut paint, P, Face::Floor, mark(Decal::Square))
        .unwrap();
    c.chalk(P, Face::Floor, 1_000);
    c.chalk(P, Face::Wall(0), 1_000);
    assert_eq!(paint, 0);
    assert_eq!(c.marks(P, Face::Floor).len(), 1);
    assert_eq!(c.chalk_count(P, Face::Floor, 120_999), 1);
    assert_eq!(c.chalk_count(P, Face::Floor, 121_000), 0);
    c.expire_chalk(121_000);
    assert_eq!(c.chalk_count(P, Face::Wall(0), 0), 0);
}

#[test]
fn uv_paint_shows_only_under_uv_light() {
    let mut c = Canvas::new(2);
    let mut paint = 2;
    let uv = Mark {
        uv: true,
        color: Color::Purple,
        ..mark(Decal::SymWarning)
    };
    c.spray(&mut paint, P, Face::Wall(1), uv).unwrap();
    c.spray(&mut paint, P, Face::Wall(1), mark(Decal::SymExit))
        .unwrap();
    assert_eq!(c.visible(P, Face::Wall(1), false).len(), 1);
    assert_eq!(c.visible(P, Face::Wall(1), true).len(), 2);
}

#[test]
fn shape_for_covers_all_junctions() {
    assert_eq!(shape_for(0b0001), (Decal::End, 0));
    assert_eq!(shape_for(0b0101), (Decal::Line, 0));
    assert_eq!(shape_for(0b1010), (Decal::Line, 1));
    assert_eq!(shape_for(0b0011), (Decal::Corner, 0));
    assert_eq!(shape_for(0b1001), (Decal::Corner, 3));
    assert_eq!(shape_for(0b0111), (Decal::Tee, 3));
    assert_eq!(shape_for(0b1111), (Decal::Cross4, 0));
}

#[test]
fn laying_a_route_reshapes_neighbours() {
    let mut c = Canvas::new(2);
    let mut paint = 10;
    let at = |x, z| (x, 0, z);
    c.lay_route(&mut paint, at(0, 0), Color::Yellow, false)
        .unwrap();
    assert_eq!(
        c.lay_route(&mut paint, at(1, 0), Color::Yellow, false),
        Ok((Decal::End, 3))
    );
    // 起点因东邻居变成尽头，朝东
    assert_eq!(c.marks(at(0, 0), Face::Floor)[0].decal, Decal::End);
    // 再向南拐：新格是尽头朝北，中间格变转角
    assert_eq!(
        c.lay_route(&mut paint, at(1, 1), Color::Yellow, false),
        Ok((Decal::End, 0))
    );
    assert_eq!(c.marks(at(1, 0), Face::Floor)[0].decal, Decal::Corner);
    assert_eq!(paint, 7);
    // 中间格再接出北侧、西侧后依次变丁字、十字
    c.lay_route(&mut paint, at(1, -1), Color::Yellow, false)
        .unwrap();
    assert_eq!(c.marks(at(1, 0), Face::Floor)[0].decal, Decal::Tee);
    c.lay_route(&mut paint, at(2, 0), Color::Yellow, false)
        .unwrap();
    assert_eq!(c.marks(at(1, 0), Face::Floor)[0].decal, Decal::Cross4);
    assert_eq!(paint, 5);
}

#[test]
fn route_reshape_is_free_and_failure_changes_nothing() {
    let mut c = Canvas::new(1);
    let mut paint = 1;
    c.lay_route(&mut paint, (0, 0, 0), Color::Red, false)
        .unwrap();
    assert_eq!(
        c.lay_route(&mut paint, (1, 0, 0), Color::Red, false),
        Err(SprayError::NoPaint)
    );
    assert_eq!(c.marks((0, 0, 0), Face::Floor)[0].decal, Decal::Line);
    assert!(c.marks((1, 0, 0), Face::Floor).is_empty());
}
