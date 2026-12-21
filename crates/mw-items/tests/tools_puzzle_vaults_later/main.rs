//! 宝库后期玩法验收：读分片，驱动 `tools_puzzle_vaults_later` 公开接口。
//! 期望值取自说明列（4/6/8/10、失误 2 次、6×6、5×5、4/6/8 个危险格、9×9）并手工推导。

mod puzzles;

use mw_items::tools_puzzle_vaults_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn read(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()).unwrap()
}

pub fn shard() -> Value {
    read("shards/tools-puzzle-vaults-later/shard.json")
}

pub fn fields(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()["fields"]
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan = read("shard-plan.json");
    let want: BTreeSet<String> = plan["tools-puzzle-vaults-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let s = shard();
    let got: BTreeSet<String> = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(got, want);
    assert_eq!(want.len(), 24);
    let none_provisional = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e.get("provisional").is_none_or(|p| p == false));
    assert!(none_provisional, "说明列没有暂定值");
}

#[test]
fn surfaces_block_hostile_spawns_and_ids_match_plan() {
    for (s, plain, cracked) in [
        (Surface::Wall, "base:vault_wall", "base:vault_wall_cracked"),
        (
            Surface::Ceiling,
            "base:vault_ceiling",
            "base:vault_ceiling_cracked",
        ),
        (
            Surface::Floor,
            "base:vault_floor",
            "base:vault_floor_cracked",
        ),
    ] {
        assert_eq!(s.block_id(false), plain);
        assert_eq!(s.block_id(true), cracked);
        assert!(!hostile_spawn_allowed(plain));
        assert_eq!(fields(plain)["hostile_spawn"], false);
        assert_eq!(fields(cracked)["restorable"], false);
    }
    assert!(hostile_spawn_allowed("base:stone"));
}

#[test]
fn cracked_surface_opens_once_with_pickaxe_and_stays_open() {
    let mut c = Cracked::new();
    assert!(!c.chisel(false), "没有镐凿不开");
    assert!(!c.is_open());
    assert!(c.chisel(true));
    assert!(c.is_open());
    assert!(!c.chisel(true), "已凿开，不可复原也不会再凿");
    assert!(c.is_open());
}

#[test]
fn lamp_border_and_room_rules() {
    assert!(!broken_lamp_emits_light());
    assert_eq!(fields("base:vault_lamp_broken")["emits_light"], false);
    assert!(border_resets_board_on_fail());
    let mut room = Room::new();
    assert!(!room.is_closed());
    assert!(room.enter(), "第一次进入触发");
    assert!(room.is_closed());
    assert!(!room.enter(), "进入一次后关闭");
}

#[test]
fn attempts_lock_room_then_refill_without_penalty() {
    let mut a = Attempts::new(3);
    assert_eq!(a.remaining(0), 3);
    assert!(a.fail(10, 100));
    assert!(a.fail(11, 100));
    assert_eq!(a.remaining(11), 1);
    assert!(a.fail(12, 100));
    assert_eq!(a.remaining(12), 0);
    assert!(!a.responsive(50), "用完后冷却内不响应");
    assert!(!a.fail(50, 100), "冷却内的失败不计");
    assert!(!a.responsive(111));
    assert!(a.responsive(112), "12 + 100 = 112 刻恢复");
    assert_eq!(a.remaining(112), 3, "冷却结束补满");
    assert!(a.fail(112, 100));
    assert_eq!(a.remaining(112), 2);
}

#[test]
fn pedestal_picks_bag_tier_by_stage() {
    let table = [1, 2, 3];
    assert_eq!(pedestal_bag_tier(0, &table), Some(1));
    assert_eq!(pedestal_bag_tier(1, &table), Some(2));
    assert_eq!(pedestal_bag_tier(9, &table), Some(3), "超出取最后一档");
    assert_eq!(pedestal_bag_tier(0, &[]), None);
}
