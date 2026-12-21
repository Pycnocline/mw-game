//! 脚手架与走道系列玩法验收：读分片，驱动 `tools_catwalks_later` 公开接口。
//! 期望值取自说明列，坐标与件数手工推导。

use mw_items::tools_catwalks_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-catwalks-later/shard.json");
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

fn ids(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want = ids(&plan["tools-catwalks-later"]);
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 22);
    assert_eq!(entry("base:fence_steel")["tier"], 2);
    assert_eq!(entry("base:catwalk_titanium")["tier"], 4);
    assert_eq!(entry("base:catwalk_cable")["tier"], 1);
}

#[test]
fn fence_matches_shard_and_rules() {
    let wood = entry("base:fence_wood");
    assert_eq!(wood["fields"]["height_milli"], FENCE_HEIGHT_MILLI);
    assert_eq!(wood["fields"]["jumpable"], false);
    assert!(fence_blocks_jump(1250));
    assert!(!fence_blocks_jump(1500));
    assert!(!fence_see_through(FenceKind::Wood));
    assert!(fence_see_through(FenceKind::Steel));
    assert_eq!(entry("base:fence_steel")["fields"]["see_through"], true);
    // 东侧是栅栏，南侧是墙，其余无。
    let links = fence_links((0, 0, 0), |p| p == (1, 0, 0), |p| p == (0, 0, 1));
    assert_eq!(links, [false, true, true, false]);
}

#[test]
fn scaffold_stacks_up_and_digs_whole_column() {
    let mut set: BTreeSet<Pos> = [(0, 0, 0)].into();
    assert!(!scaffold_can_place(&set, (0, 2, 0)));
    for y in 1..=3 {
        assert!(scaffold_can_place(&set, (0, y, 0)));
        set.insert((0, y, 0));
    }
    set.insert((5, 0, 0));
    // 挖中间一块，整根四块收回，返还 4 件，别处不受影响。
    let (cells, refund) = scaffold_dig(&mut set, (0, 2, 0));
    assert_eq!(cells, vec![(0, 0, 0), (0, 1, 0), (0, 2, 0), (0, 3, 0)]);
    assert_eq!(refund, 4);
    assert_eq!(set, [(5, 0, 0)].into());
    assert_eq!(scaffold_dig(&mut set, (9, 9, 9)), (vec![], 0));
}

#[test]
fn rope_ladder_hangs_and_collects_from_bottom() {
    let solid = |p: Pos| p == (0, 10, 0);
    let mut set = BTreeSet::new();
    assert!(!rope_ladder_can_place(&set, (0, 8, 0), solid));
    for y in (7..=9).rev() {
        assert!(rope_ladder_can_place(&set, (0, y, 0), solid));
        set.insert((0, y, 0));
    }
    // 点中间不起作用，点最下端整根收回，空手与扳手一致。
    assert!(rope_ladder_collect(&mut set, (0, 8, 0), Hand::Bare).is_empty());
    assert_eq!(set.len(), 3);
    let got = rope_ladder_collect(&mut set, (0, 7, 0), Hand::Wrench);
    assert_eq!(got, vec![(0, 7, 0), (0, 8, 0), (0, 9, 0)]);
    assert!(set.is_empty());
}

#[test]
fn rail_links_and_wrench_toggle() {
    let walk = |p: Pos| p == (1, 0, 0) || p == (0, 0, 1);
    let mut r = RailState::default();
    assert_eq!(r.links((0, 0, 0), walk), [false, true, true, false]);
    r.toggle(1, Hand::Bare); // 空手不起作用
    assert_eq!(r.links((0, 0, 0), walk), [false, true, true, false]);
    r.toggle(1, Hand::Wrench);
    assert_eq!(r.links((0, 0, 0), walk), [false, false, true, false]);
    r.toggle(1, Hand::Wrench);
    assert_eq!(r.links((0, 0, 0), walk), [false, true, true, false]);
}

#[test]
fn stair_cable_and_boardwalk() {
    // 朝东：下层入口在西侧同高，上层出口在东侧高一格。
    assert_eq!(stair_ends((0, 0, 0), 1), ((-1, 0, 0), (1, 1, 0)));
    assert!(stair_connected((0, 0, 0), 1, |p| p == (-1, 0, 0) || p == (1, 1, 0)));
    assert!(!stair_connected((0, 0, 0), 1, |p| p == (-1, 0, 0)));
    assert!(cable_can_start((3, 5, 3), |p| p == (3, 5, 3)));
    assert!(!cable_can_start((0, 0, 0), |_| false));
    assert_eq!(
        cable_path((0, 4, 0), (4, 0, 0)),
        vec![(0, 4, 0), (1, 3, 0), (2, 2, 0), (3, 1, 0), (4, 0, 0)]
    );
    assert_eq!(cable_path((1, 1, 1), (1, 1, 1)), vec![(1, 1, 1)]);
    assert_eq!(
        entry("base:boardwalk_plank")["fields"]["speed_bonus_permille"],
        BOARDWALK_SPEED_BONUS_PERMILLE
    );
    assert!(boardwalk_can_place(true) && !boardwalk_can_place(false));
}
