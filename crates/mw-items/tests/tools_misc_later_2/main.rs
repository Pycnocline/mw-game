//! 工具与装备零散条目（后期组 2）玩法验收：读分片，驱动 `tools_misc_later_2`。
//! 期望值取自 Issue 说明列（5×5×3、9 格、3×3、60 秒、1 至 8 档、+10% 等）并手工推导。

mod gear;
mod ui;

use mw_coord::Coord;
use mw_items::tools_misc_later_2::frame_tool::*;
use mw_items::tools_misc_later_2::gadgets::*;
use mw_items::tools_misc_later_2::sensors::*;
use mw_items::tools_misc_later_2::wrench::*;
use mw_items::tools_misc_later_2::Axis;
use mw_items::{Inventory, ItemRegistry, ItemStack};
use serde_json::Value;
use std::collections::BTreeSet;

pub fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub fn entry(id: &str) -> Value {
    read("shards/tools-misc-later-2/shard.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

pub fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"stone","name":"Stone","category":"material","max_stack":64},
            {"key":"wood","name":"Wood","category":"material","max_stack":64},
            {"key":"plank","name":"Plank","category":"material","max_stack":64}
        ]}"#,
    )
    .unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let ids = |v: &Value| -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|e| e.as_str().unwrap().to_owned())
            .collect()
    };
    let want = ids(&read("shard-plan.json")["tools-misc-later-2"]);
    let entries = read("shards/tools-misc-later-2/shard.json")["entries"].clone();
    let have: BTreeSet<String> = entries
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 25);
    assert_eq!(want, have);
    assert_eq!(entries.as_array().unwrap().len(), 25, "id 不重复");
}

#[test]
fn overlays_only_on_top_and_keep_physics() {
    for (o, id) in [
        (Overlay::Snow, "base:frame_overlay_snow"),
        (Overlay::Vine, "base:frame_overlay_vine"),
        (Overlay::Moss, "base:frame_overlay_moss"),
    ] {
        assert_eq!(o.id(), id);
        assert_eq!(entry(id)["fields"]["changes_physics"], false);
        assert_eq!(physics_with_overlay(&(7, 3), o), (7, 3));
    }
    assert!(
        overlay_allowed(Face::Top)
            && !overlay_allowed(Face::Bottom)
            && !overlay_allowed(Face::Side)
    );
}

#[test]
fn frame_tool_switch_strip_copy() {
    let mut st = FrameState {
        shape: "base:frame_stair".into(),
        facing: Some("base:stone".into()),
    };
    let mut clip = None;
    use_tool(&mut st, FrameOp::Copy, &mut clip);
    assert_eq!(clip.as_deref(), Some("base:stone"));
    assert_eq!(st.facing.as_deref(), Some("base:stone"), "复制不改变框架");
    use_tool(&mut st, FrameOp::Switch, &mut clip);
    assert_eq!(st.shape, "base:frame_layer");
    use_tool(&mut st, FrameOp::Switch, &mut clip);
    assert_eq!(st.shape, "base:frame_slope", "循环回到第一项");
    let out = use_tool(&mut st, FrameOp::Strip, &mut clip);
    assert_eq!(out.returned.as_deref(), Some("base:stone"));
    assert_eq!(st.facing, None);
    assert_eq!(use_tool(&mut st, FrameOp::Strip, &mut clip).returned, None);
    st.shape = "base:other".into();
    use_tool(&mut st, FrameOp::Switch, &mut clip);
    assert_eq!(st.shape, "base:other");
}

#[test]
fn target_block_counts_hits() {
    let mut t = TargetBlock::default();
    assert!(!t.signal());
    assert_eq!(t.hit(), 1);
    assert!(t.signal());
    t.release_signal();
    assert!(!t.signal());
    assert_eq!((t.hit(), t.hits()), (2, 2));
}

#[test]
fn pedometer_readout_and_stats() {
    let mut s = PersonalStats::default();
    record_steps(&mut s, 120);
    record_steps(&mut s, 30);
    assert_eq!(s.steps, 150);
    // 4500 毫米用 3000 毫秒：4500 × 1000 ÷ 3000 = 1500 毫米每秒。
    let r = pedometer_readout(true, &s, 4500, 3000).unwrap();
    assert_eq!((r.steps, r.speed_mm_per_s), (150, 1500));
    assert!(pedometer_readout(false, &s, 4500, 3000).is_none());
    assert_eq!(
        pedometer_readout(true, &s, 100, 0).unwrap().speed_mm_per_s,
        0
    );
}

#[test]
fn drop_collector_5x5x3_and_9_slots() {
    let r = reg();
    let stone = r.id("stone").unwrap();
    let mut c = DropCollector::new((10, 10, 10));
    assert_eq!(COLLECTOR_SLOTS, 9);
    assert_eq!(COLLECTOR_SIZE, (5, 3, 5));
    assert!(c.in_range((12, 11, 12)) && c.in_range((8, 9, 8)));
    assert!(!c.in_range((13, 10, 10)) && !c.in_range((10, 12, 10)) && !c.in_range((10, 10, 7)));
    let far = ItemStack::new(stone, 5);
    assert_eq!(c.absorb(&r, (20, 10, 10), far), Some(far), "范围外不吸");
    assert_eq!(c.absorb(&r, (11, 10, 10), ItemStack::new(stone, 500)), None);
    // 9 格 × 64 = 576，已有 500，再来 100 只能放下 76，余 24。
    assert_eq!(
        c.absorb(&r, (10, 10, 10), ItemStack::new(stone, 100)),
        Some(ItemStack::new(stone, 24))
    );
    assert_eq!(c.store().count(stone), 576);
    assert_eq!(c.extract(0, 10), Some(ItemStack::new(stone, 10)));
    assert_eq!(c.extract(9, 1), None);
    assert_eq!(c.power_cost(), 0);
    let _: &Inventory = c.store();
}

#[test]
fn machete_clears_only_plants_in_3x3() {
    let world = |p: (Coord, Coord, Coord)| match p {
        (0, 0, 0) => Some(Growth::Grass),
        (1, 1, 0) => Some(Growth::Leaf),
        (-1, 0, 0) => Some(Growth::Vine),
        (2, 0, 0) => Some(Growth::Grass), // 超出 3×3
        (0, 0, 1) => Some(Growth::Grass), // 不在垂直于朝向的平面内
        _ => None,                        // (0,1,0) 等其他方块不受影响
    };
    let s = machete_sweep((0, 0, 0), Axis::Z, &world);
    assert_eq!(
        s.cleared,
        vec![
            ((-1, 0, 0), Growth::Vine),
            ((0, 0, 0), Growth::Grass),
            ((1, 1, 0), Growth::Leaf)
        ]
    );
    assert_eq!(s.wear_events, 1);
    let s = machete_sweep((0, 0, 0), Axis::X, &world);
    assert_eq!(
        s.cleared,
        vec![((0, 0, 0), Growth::Grass), ((0, 0, 1), Growth::Grass)]
    );
}

#[test]
fn wrench_rotate_and_checked_dismantle() {
    let mut f = Facing::North;
    let seq: Vec<Facing> = (0..4)
        .map(|_| {
            f = rotate(f);
            f
        })
        .collect();
    assert_eq!(
        seq,
        vec![Facing::East, Facing::South, Facing::West, Facing::North]
    );
    let t = Target { id: 7, version: 3 };
    let faces = [1, 2, 3, 4, 5, 6];
    assert_eq!(
        confirm_dismantle(t, t, true, faces),
        Ok(Dismantled { faces })
    );
    let other = Target { id: 8, version: 3 };
    assert_eq!(
        confirm_dismantle(t, other, true, faces),
        Err(DismantleError::IdentityChanged)
    );
    let newer = Target { id: 7, version: 4 };
    assert_eq!(
        confirm_dismantle(t, newer, true, faces),
        Err(DismantleError::VersionChanged)
    );
    assert_eq!(
        confirm_dismantle(t, t, false, faces),
        Err(DismantleError::NoPermission)
    );
    let both = Target { id: 9, version: 9 };
    assert_eq!(
        confirm_dismantle(t, both, false, faces),
        Err(DismantleError::IdentityChanged)
    );
}

#[test]
fn sensors_day_night_and_moon() {
    let mut d = DaylightSensor::default();
    assert!(d.output(true) && !d.output(false));
    d.flip();
    assert!(d.inverted() && !d.output(true) && d.output(false));
    assert_eq!(
        (moon_strength(0), moon_strength(7), moon_strength(8)),
        (Some(1), Some(8), None)
    );
    assert_eq!(MOON_PHASES, 8);
    assert_eq!(entry("base:moon_sensor")["fields"]["strength_max"], 8);
}
