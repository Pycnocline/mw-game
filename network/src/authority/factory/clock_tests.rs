//! 工厂时钟：随工厂域存档、重启从它起算、只前进不后退。

use super::clock::FACTORY_CLOCK_STATE;
use super::domain_tests::{host_with_crusher, plan, registry};
use super::FactoryHost;
use crate::authority::terrain::TerrainSnapshot;
use mw_save::{ChunkStore, DirStore, StateStore};
use std::collections::BTreeMap;

fn empty() -> TerrainSnapshot {
    TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::new(),
    }
}

#[test]
fn the_clock_only_moves_forward() {
    let reg = registry();
    let mut host = host_with_crusher(&reg, None);
    host.step(&empty(), &BTreeMap::new(), 5000).unwrap();
    assert_eq!(host.clock_ms(), 5000);
    // 世界钟落后于工厂钟时工厂不动，也不倒退。
    host.step(&empty(), &BTreeMap::new(), 3000).unwrap();
    assert_eq!(host.clock_ms(), 5000);
}

#[test]
fn the_clock_is_saved_with_the_domains_and_wins_over_the_world_clock_at_open() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    {
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        let mut host = host_with_crusher(&reg, Some(&mut store));
        host.step(&empty(), &BTreeMap::new(), 7000).unwrap();
        store.begin_batch();
        host.save(&mut store).unwrap();
        store.flush().unwrap();
    }
    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    // 世界钟只到 2000（重启后回到边界），工厂钟仍是存下的 7000。
    let host = FactoryHost::for_plan(&plan(), &reg, (1, 2000), &mut store)
        .unwrap()
        .expect("factory");
    assert_eq!(host.clock_ms(), 7000);
}

#[test]
fn an_old_save_without_a_clock_starts_from_the_world_clock() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let host = FactoryHost::for_plan(&plan(), &reg, (1, 2000), &mut store)
        .unwrap()
        .expect("factory");
    assert_eq!(host.clock_ms(), 2000);
}

#[test]
fn a_malformed_clock_domain_refuses_to_open() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    store.begin_batch();
    store.write_state(FACTORY_CLOCK_STATE, &[1, 2]).unwrap();
    store.flush().unwrap();
    assert!(FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store).is_err());
}

#[test]
fn imported_vacuum_keeps_266ms_until_next_pulse_even_after_crash() {
    use super::vacuum_tests::{server, step};
    use crate::authority::{handoff::HandoffLog, handoff_replay::recover};
    use mw_mod_drops::DROPS_ID;
    use mw_runtime::RawCmd;

    let pos = [2, 1, 1];
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    {
        let mut st = server(&[pos], 200, 1);
        let state = &mut st.factory.as_mut().unwrap().state;
        state.advance(1234).unwrap();
        state.vacuum.skip_to(1234);
        // 单机存档没有独立服的 authority-factory-clock。
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        store.begin_batch();
        assert!(state.save_domains(&mut store).is_empty());
        store.flush().unwrap();
    }
    let initial = || {
        let mut st = server(&[pos], 200, 1);
        let mut store = DirStore::open(dir.path(), &reg).unwrap();
        st.factory = FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store).unwrap();
        st.sync_factory().unwrap();
        assert_eq!(st.factory.as_ref().unwrap().next_world_pulse(), Some(266));
        st.world
            .submit(RawCmd {
                target: DROPS_ID.into(),
                player: 77,
                op: 1,
                expected_revision: 0,
                payload: b"spawn 2500 1500 1500 0 0 0 0 3 0".to_vec(),
            })
            .unwrap();
        st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
        st
    };
    let mut st = initial();
    step(&mut st);
    assert_eq!(st.chests.rev(), 0);
    step(&mut st);
    assert_eq!(st.chests.containers.get(pos).unwrap().total(), 3);
    drop(st);
    let mut back = initial();
    let out = recover(&mut back, 0).unwrap();
    assert_eq!((out.redone, out.factory_ms), (1, 266));
    assert_eq!(back.world.now_ms(), 0);
    assert_eq!(back.factory.as_ref().unwrap().next_world_pulse(), Some(766));
    step(&mut back);
    assert_eq!(back.factory.as_ref().unwrap().next_world_pulse(), Some(766));
    assert_eq!(back.chests.containers.get(pos).unwrap().total(), 3);
}
