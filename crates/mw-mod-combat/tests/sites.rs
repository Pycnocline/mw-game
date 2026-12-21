//! 地面设施经 `base:combat` 命令走通：尖桩伤害与减速、路障与护墙受损修复拆除、警报器信号、存档重载。
//! 期望值按规则常量手算：尖桩伤害 2、减速 40% 持续 2 秒，路障耐久 40，护墙耐久 60，捕兽夹定身 3 秒。
use mw_mod_combat::{CombatModule, CombatSnapshot, COMBAT_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build() -> World {
    let mut set = ModuleSet::new();
    set.add(CombatModule);
    set.build(WorldConfig {
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}
fn run(w: &mut World, text: &str) -> Result<u32, String> {
    let rev = w.revision(COMBAT_ID).unwrap();
    let receipt = w
        .submit(RawCmd {
            target: COMBAT_ID.into(),
            player: 1,
            op: rev + 1,
            expected_revision: rev,
            payload: text.as_bytes().to_vec(),
        })
        .map_err(|_| text.to_string())?;
    Ok(u32::from_le_bytes(receipt.output[..4].try_into().unwrap()))
}
fn snap(w: &World) -> &CombatSnapshot {
    w.snapshot::<CombatSnapshot>().unwrap().1
}
fn all(w: &mut World, cmds: &[&str]) {
    for c in cmds {
        run(w, c).unwrap_or_else(|e| panic!("命令失败：{e}"));
    }
}

#[test]
fn spike_hurts_and_slows_in_the_running_world_and_survives_reload() {
    let mut w = build();
    all(
        &mut w,
        &["adopt 1 base:mob_wanderer 3 5 3 10 10 0 -", "spike 3 5 3"],
    );
    w.advance(1000).unwrap();
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 8);
    let s = snap(&w).later.sites.status[&1];
    // 第 1000 毫秒记下，持续到 3000 毫秒（不含），减速 40%。
    assert_eq!((s.slow_percent, s.slow_until_ms), (40, 3_000));
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut next = build();
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    assert_eq!(snap(&next).later.sites, snap(&w).later.sites);
}

#[test]
fn barricade_and_wall_take_damage_repair_and_come_down() {
    let mut w = build();
    all(&mut w, &["barricade 1 2 3", "wall 4 2 3", "siren 0 0 0"]);
    assert_eq!(run(&mut w, "site_hit 1 2 3 15"), Ok(0));
    assert_eq!(snap(&w).later.sites.barricades[&[1, 2, 3]].hp(), 25);
    // 再打 25 点恰好归零，毁了返回 1；修复回满 40。
    assert_eq!(run(&mut w, "site_hit 1 2 3 25"), Ok(1));
    assert_eq!(run(&mut w, "site_repair 1 2 3 100"), Ok(40));
    assert_eq!(run(&mut w, "site_hit 4 2 3 10"), Ok(0));
    assert_eq!(run(&mut w, "site_repair 4 2 3 100"), Ok(10));
    assert!(run(&mut w, "site_hit 9 9 9 1").is_err());
    all(&mut w, &["siren_power 0 0 0 1"]);
    assert!(run(&mut w, "siren_power 1 1 1 1").is_err());
    assert!(snap(&w).later.sites.sirens[&[0, 0, 0]]);
    assert_eq!(run(&mut w, "site_remove 1 2 3"), Ok(1));
    assert_eq!(run(&mut w, "site_remove 1 2 3"), Ok(0));
    assert!(snap(&w).later.sites.barricades.is_empty());
}

#[test]
fn snare_roots_for_three_seconds() {
    let mut w = build();
    all(
        &mut w,
        &["adopt 1 base:mob_wanderer 4 0 0 10 10 0 -", "snare 4 0 0"],
    );
    w.advance(1000).unwrap();
    let s = snap(&w).later.sites.status[&1];
    assert_eq!(s.root_until_ms, 4_000);
    assert!(run(&mut w, "slow 1 0 101 1000").is_err());
}
