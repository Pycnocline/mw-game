//! 用一套真实操作对每个模块核对跨线程、切段、存档、幂等和停用。
use super::*;
use mw_runtime::MemoryStore;

#[test]
fn roundtrip_every_module() {
    for c in catalog::catalog() {
        let mut reference = c.build(1).unwrap();
        c.apply(&mut reference, false).unwrap();
        reference.advance(c.ms).unwrap();
        for n in [1, 2, 4, 8] {
            let mut w = c.build(n).unwrap();
            c.apply(&mut w, true).unwrap();
            let split = c.ms / 3;
            w.advance(split).unwrap();
            let mut store = MemoryStore::default();
            w.save(&mut store).unwrap();
            let mut restored = c.build(n).unwrap();
            restored
                .load(&mut store)
                .unwrap_or_else(|e| panic!("{} {e:?}", c.id));
            assert_eq!(w.digest(), restored.digest(), "{} 读档", c.id);
            restored.advance(c.ms - split).unwrap();
            assert_eq!(reference.digest(), restored.digest(), "{} {n} 线程", c.id);
        }
    }
}

#[test]
fn player_can_omit_each_module_in_turn() {
    for c in catalog::catalog() {
        let mut set = ModuleSet::new();
        set.add(mw_mod_power::PowerModule::new(mw_mod_power::Strategy::Flow));
        extend(&mut set, None).unwrap();
        set.disable(c.id);
        let mut w = set
            .build(WorldConfig::default())
            .unwrap_or_else(|e| panic!("禁用 {} 后 {e:?}", c.id));
        assert!(w.revision(c.id).is_none());
        w.advance(100).unwrap();
        let mut state = MemoryStore::default();
        w.save(&mut state).unwrap();
        let saved = w.digest();
        w.advance(31).unwrap();
        w.load(&mut state).unwrap();
        assert_eq!(saved, w.digest(), "停用 {} 后仍能恢复", c.id);
        assert!(w
            .revision(if c.id == "base:power" {
                "base:research"
            } else {
                "base:power"
            })
            .is_some());
    }
}

fn complete_world(n: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(mw_mod_power::PowerModule::new(mw_mod_power::Strategy::Flow));
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/mw-content/data/catalog");
    extend(&mut set, Some(&dir)).unwrap();
    let world = set
        .build(WorldConfig {
            threads: n,
            seed: 42,
            ..Default::default()
        })
        .unwrap();
    for shard in mw_content::load_dir(&dir).unwrap() {
        for e in &shard.entries {
            assert!(world.handle(&e.kind, &e.id).is_some(), "未登记 {}", e.id);
        }
    }
    world
}

#[test]
fn all_catalog_entries_survive_full_game_replay() {
    let mut w = complete_world(1);
    let mut first = 0;
    for scenario in catalog::catalog() {
        scenario.apply_from(&mut w, true, first).unwrap();
        first += scenario.commands.len() as u64;
    }
    w.advance(1337).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let at_save = w.digest();
    w.advance(8663).unwrap();
    let machines = w.snapshot::<mw_mod_machine::MachineSnapshot>().unwrap().1;
    assert_eq!(machines.machines[0].output_total, 3, "有电时三批工件应完工");
    for n in [2, 4, 8] {
        let mut copy = complete_world(n);
        copy.load(&mut store).unwrap();
        assert_eq!(at_save, copy.digest());
        for t in [1, 99, 53, 8510] {
            copy.advance(t).unwrap();
        }
        assert_eq!(w.digest(), copy.digest(), "{n} 线程全模块回放");
    }
}
