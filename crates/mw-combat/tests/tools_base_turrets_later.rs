//! 基地炮台（后期）内容组玩法验收：读分片，驱动 `tools_base_turrets_later`。
//! 期望值由 Issue 说明列独立推导。

use mw_combat::tools_base_turrets_later::*;
use mw_coord::coord;
use serde_json::Value;
use std::collections::BTreeSet;

fn read(name: &str) -> Value {
    let path = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn shard() -> Value {
    read("shards/tools-base-turrets-later/shard.json")
}

fn entry(id: &str) -> Value {
    let s = shard();
    let e = s["entries"].as_array().unwrap();
    e.iter().find(|e| e["id"] == id).unwrap().clone()
}

fn mob(id: u64, x: i32, kind: Kind) -> Creature {
    Creature {
        id,
        pos: [coord(x), 0, 0],
        kind,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let plan = read("shard-plan.json");
    let want: BTreeSet<&str> = plan["tools-base-turrets-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let s = shard();
    let got: BTreeSet<&str> = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(want.len(), 14);
    assert_eq!(got, want);
}

#[test]
fn t3_tower_numbers_match_data_and_only_hits_hostiles() {
    let f = entry("base:guard_turret_t3")["fields"].clone();
    assert_eq!(f["range_cells"], 32);
    assert_eq!(f["damage"], 16);
    assert_eq!(f["energy_per_shot"], 800);
    let mut t = Tower::new(TowerTier::T3, 4000);
    t.charge(4000);
    let crowd = [
        mob(1, 5, Kind::Player),
        mob(2, 6, Kind::Neutral),
        mob(3, 32, Kind::Surface),
        mob(4, 33, Kind::Surface),
    ];
    let shots = t.tick(1000, [0; 3], &crowd);
    assert_eq!(shots.len(), 1);
    assert_eq!(
        (shots[0].target, shots[0].damage, shots[0].energy),
        (3, 16, 800)
    );
    assert_eq!(t.energy(), 3200);
    assert!(t.tick(1000, [0; 3], &crowd[..2]).is_empty());
    let mut far = Tower::new(TowerTier::T3, 800);
    far.charge(800);
    assert!(far.tick(1000, [0; 3], &crowd[3..]).is_empty());
}

#[test]
fn lower_tiers_follow_the_registry() {
    assert_eq!(TowerTier::T1.stats(), (16, 6, 200));
    assert_eq!(TowerTier::T2.stats(), (24, 10, 400));
    let mut t = Tower::new(TowerTier::T1, 1000);
    t.charge(1000);
    let shots = t.tick(3000, [0; 3], &[mob(1, 16, Kind::Cave)]);
    assert_eq!(
        shots.iter().map(|s| s.at_ms).collect::<Vec<_>>(),
        [0, 1000, 2000]
    );
}

#[test]
fn upgrades_change_stats_and_obey_slot_rules() {
    for (id, key, val) in [
        ("base:turret_upgrade_rate", "rate_percent", 25),
        ("base:turret_upgrade_range", "range_add_cells", 8),
        ("base:turret_upgrade_efficiency", "energy_percent", -25),
    ] {
        let f = entry(id)["fields"].clone();
        assert_eq!(f[key], val);
        assert_eq!(f["max_per_tower"], 2);
    }
    let mut t = Tower::new(TowerTier::T3, 10_000);
    assert_eq!(
        (t.range(), t.shot_energy(), t.interval_ms()),
        (32, 800, 1000)
    );
    assert_eq!(t.add_upgrade(Upgrade::Rate), Ok(()));
    assert_eq!(t.add_upgrade(Upgrade::Rate), Err(UpgradeError::Duplicate));
    assert_eq!(t.add_upgrade(Upgrade::Range), Ok(()));
    assert_eq!(t.add_upgrade(Upgrade::Efficiency), Err(UpgradeError::Full));
    assert_eq!(
        (t.range(), t.shot_energy(), t.interval_ms()),
        (40, 800, 800)
    );
    t.charge(10_000);
    let shots = t.tick(2000, [0; 3], &[mob(1, 40, Kind::Elite)]);
    assert_eq!(
        shots.iter().map(|s| s.at_ms).collect::<Vec<_>>(),
        [0, 800, 1600]
    );
    let mut e = Tower::new(TowerTier::T3, 10_000);
    e.add_upgrade(Upgrade::Efficiency).unwrap();
    assert_eq!(e.shot_energy(), 600);
}

#[test]
fn expander_carries_twenty_shots_without_power() {
    assert_eq!(
        entry("base:turret_power_expander")["fields"]["extra_shots_without_power"],
        20
    );
    let mut t = Tower::new(TowerTier::T1, 200);
    t.attach_expander();
    assert_eq!(t.reserve(), 20);
    let foe = [mob(1, 3, Kind::Surface)];
    let shots = t.tick(25_000, [0; 3], &foe);
    assert_eq!(shots.len(), 20);
    assert!(shots.iter().all(|s| s.energy == 0));
    assert!(t.tick(1000, [0; 3], &foe).is_empty());
    t.charge(200);
    assert_eq!(t.reserve(), 20);
    assert_eq!(t.tick(1000, [0; 3], &foe)[0].energy, 200);
}

#[test]
fn target_list_excludes_unchecked_categories_and_locks_non_hostiles() {
    let mut list = TargetList::default();
    assert!(!list.set(Kind::Player, true));
    assert!(!list.set(Kind::Neutral, true));
    assert!(!list.allows(Kind::Player) && !list.allows(Kind::Neutral));
    assert!(list.set(Kind::Surface, false));
    let mut t = Tower::new(TowerTier::T2, 400);
    t.charge(400);
    t.targets = list;
    let shots = t.tick(
        1000,
        [0; 3],
        &[mob(1, 2, Kind::Surface), mob(2, 9, Kind::Cave)],
    );
    assert_eq!(shots[0].target, 2);
}

#[test]
fn range_overlay_follows_effective_range() {
    assert_eq!(entry("base:turret_range_overlay")["kind"], "data");
    let mut t = Tower::new(TowerTier::T2, 400);
    assert_eq!(t.range(), 24);
    t.add_upgrade(Upgrade::Range).unwrap();
    assert_eq!(t.range(), 32);
}

#[test]
fn snare_hits_hostiles_once_until_rearmed() {
    let f = entry("base:snare_trap")["fields"].clone();
    assert_eq!(
        (f["damage"].as_u64(), f["root_ms"].as_u64()),
        (Some(4), Some(3000))
    );
    let mut s = SnareTrap::default();
    assert_eq!(s.step_on(Kind::Player), None);
    assert_eq!(s.step_on(Kind::Neutral), None);
    let hit = s.step_on(Kind::Cave).unwrap();
    assert_eq!((hit.damage, hit.root_ms), (4, 3000));
    assert_eq!(s.step_on(Kind::Surface), None);
    s.rearm();
    assert!(s.step_on(Kind::Elite).is_some());
}

#[test]
fn stake_ignores_player_and_neutral() {
    let s = SpikeStake {
        damage: 2,
        slow_percent: 40,
    };
    assert_eq!(s.step_on(Kind::Player), None);
    assert_eq!(s.step_on(Kind::Neutral), None);
    let hit = s.step_on(Kind::Surface).unwrap();
    assert_eq!((hit.damage, hit.slow_percent, hit.root_ms), (2, 40, 0));
}

#[test]
fn barricade_and_wall_break_and_repair() {
    let mut b = Durable::new(10);
    assert!(b.blocks(Kind::Surface) && !b.blocks(Kind::Player));
    assert!(!b.hit(4));
    assert!(b.hit(6));
    assert!(!b.blocks(Kind::Surface));
    assert_eq!(b.repair(100), 10);
    assert!(b.standing());
    let mut wall = Durable::new(5);
    assert_eq!(wall_absorb(&mut wall, 50), 0);
    assert_eq!(wall_absorb(&mut wall, 7), 7);
    wall.repair(5);
    assert_eq!(wall_absorb(&mut wall, 1), 0);
}

#[test]
fn siren_alerts_players_in_range_only_with_signal() {
    let players = [
        mob(1, 32, Kind::Player),
        mob(2, 33, Kind::Player),
        mob(3, 1, Kind::Surface),
    ];
    assert!(Siren::default().alerted([0; 3], &players).is_empty());
    assert_eq!(Siren { powered: true }.alerted([0; 3], &players), [1]);
}
