//! COMBAT 实际命令记录的幂等、读档、线程与停用验证。
use mw_mod_combat::{CombatModule, CombatSnapshot, COMBAT_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build(threads: usize, enabled: bool) -> World {
    let mut set = ModuleSet::new();
    set.add(CombatModule);
    if !enabled {
        set.disable(COMBAT_ID);
    }
    set.build(WorldConfig {
        threads,
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}

fn run(w: &mut World, player: u64, text: &str) -> Result<Vec<u8>, String> {
    let expected_revision = w.revision(COMBAT_ID).unwrap();
    let cmd = RawCmd {
        target: COMBAT_ID.into(),
        player,
        op: expected_revision + 1,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    };
    let before = w.digest();
    let Ok(receipt) = w.submit(cmd.clone()) else {
        assert_eq!(before, w.digest());
        return Err(text.into());
    };
    let after = w.digest();
    assert_eq!(w.submit(cmd).unwrap(), receipt);
    assert_eq!(after, w.digest());
    Ok(receipt.output)
}

fn snap(w: &World) -> &CombatSnapshot {
    w.snapshot::<CombatSnapshot>().unwrap().1
}

fn reload(w: &World, threads: usize) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut off = build(1, false);
    assert_eq!(off.load(&mut store).unwrap().kept_domains, vec![COMBAT_ID]);
    assert!(off.snapshot::<CombatSnapshot>().is_none());
    off.save(&mut store).unwrap();
    off.step().unwrap();
    let mut next = build(threads, true);
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    next
}

#[test]
fn target_death_changes_next_tower_target_and_save_does_not_reapply_damage() {
    let play = |threads, steps: &[u64]| {
        let mut w = build(threads, true);
        assert!(w.handle("entity", "base:mob_wanderer").is_some());
        for command in [
            "spawn 1 base:mob_wanderer 1 0 0 10 0 5",
            "spawn 2 base:mob_slinger 3 0 0 20 3 1",
            "turret 0 0 0 1 1000",
            "turret 2 0 0 1 600",
            "hit 1 4",
        ] {
            run(&mut w, 1, command).unwrap();
        }
        w.advance(999).unwrap();
        assert_eq!(snap(&w).enemies[&1].fighter.hp, 6);
        let mut w = reload(&w, threads);
        for &ms in steps {
            w.advance(ms).unwrap();
        }
        assert_eq!(snap(&w).kills, 1);
        assert_eq!(snap(&w).enemies[&2].fighter.hp, 14);
        assert_eq!(snap(&w).towers[&[0, 0, 0]].energy(), 800);
        let mut w = reload(&w, threads);
        w.advance(2000).unwrap();
        assert_eq!(snap(&w).kills, 2);
        assert!(snap(&w).enemies.is_empty());
        assert!(run(&mut w, 1, "hit 2 1").is_err());
        w.digest()
    };
    let expected = play(1, &[1000]);
    for threads in [2, 4, 8] {
        assert_eq!(play(threads, &[1, 8, 991]), expected);
    }
}

#[test]
fn spawn_light_power_and_range_edges() {
    let mut w = build(1, true);
    for text in [
        "turret 0 0 0 0 20",
        "spawn 1 base:mob_wanderer 1 0 0 20 4 20",
        "spawn 1 base:none 1 0 0 20 0 40",
        "spawn 1 base:mob_wanderer 1 0 0 0 0 40",
    ] {
        assert!(run(&mut w, 1, text).is_err());
    }
    run(&mut w, 1, "spawn 1 base:mob_wanderer 17 0 0 20 3 64").unwrap();
    run(&mut w, 1, "turret 0 0 0 1 199").unwrap();
    w.advance(5000).unwrap();
    assert!(snap(&w).due_ms.is_none());
    assert_eq!(snap(&w).towers[&[0, 0, 0]].energy(), 199);
    run(&mut w, 1, "move 1 16 0 0").unwrap();
    w.advance(1000).unwrap();
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 20);
    run(&mut w, 1, "charge 0 0 0 1").unwrap();
    w.advance(1000).unwrap();
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 14);
    assert!(snap(&w).due_ms.is_none());
}

#[test]
fn elite_regen_uses_world_seed_and_stops_at_cap() {
    use mw_combat::{elite_roll, judge, pick_affixes, Affix};
    let id = (1..10_000)
        .find(|&id| {
            let roll = |n| judge(17, &[id, n]);
            elite_roll(true, 65, roll(0))
                && pick_affixes(roll(1), roll(2), roll(3)).contains(&Affix::Regen)
        })
        .unwrap();
    let mut w = build(1, true);
    run(
        &mut w,
        1,
        &format!("spawn {id} base:mob_wanderer 1 0 0 20 0 65"),
    )
    .unwrap();
    let max = snap(&w).enemies[&id].fighter.max_hp;
    run(&mut w, 1, &format!("hit {id} 2")).unwrap();
    let mut w = reload(&w, 4);
    w.advance(1999).unwrap();
    assert_eq!(snap(&w).enemies[&id].fighter.hp, max - 1);
    w.advance(1).unwrap();
    assert_eq!(snap(&w).enemies[&id].fighter.hp, max);
    assert!(snap(&w).due_ms.is_none());
}
