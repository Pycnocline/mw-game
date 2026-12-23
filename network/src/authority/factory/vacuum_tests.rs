//! 联机吸物箱直接走运行时的物理、两域交接与日志，核对不同刻长和崩溃恢复。
use super::domain_tests::{plan, registry};
use super::FactoryHost;
use crate::authority::{
    chests::ChestHost,
    handoff::HandoffLog,
    handoff_replay::recover,
    pack_wire,
    players::Players,
    publish::build_publications,
    state::AuthorityState,
    terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID},
};
use mw_factory_host::{SNAPSHOT_CARD, VACUUM_BLOCK};
use mw_items::ItemStack;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, AIR};
use std::sync::Arc;

const A: [i32; 3] = [2, 1, 1];
const B: [i32; 3] = [3, 1, 1];

pub(super) fn server(positions: &[[i32; 3]], tick_ms: u32, threads: usize) -> AuthorityState {
    let reg = registry();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let blocks = Arc::new(NameTable::from_registry(&reg));
    let raw = "base:copper_ore,base:iron_ore,base:cable_t0,base:crusher_t2,base:port_item_in,base:cleanroom_panel,base:plant_wall,base:chest_vacuum";
    let names = Arc::new(NameTable::from_names(
        raw.split(',').map(String::from).collect(),
    ));
    let mut chunk = Chunk::filled(AIR);
    for &[x, y, z] in positions {
        chunk.set(
            BlockPos::new(x, y, z).local(),
            reg.lookup(VACUUM_BLOCK).unwrap(),
        );
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*blocks).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    pack_wire::add_drops(&mut set, Some(&plan()), &blocks, None);
    let world = set
        .build(WorldConfig {
            tick_ms,
            threads,
            ..Default::default()
        })
        .unwrap();
    let chunks = &world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1
        .chunks;
    let (published, grouped) = build_publications(
        &chunks.keys().copied().collect(),
        (1, 0),
        chunks,
        None,
        &blocks,
        &names,
        true,
    )
    .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        blocks,
        names,
        Arc::new(std::sync::RwLock::new(published)),
        grouped,
    );
    let (items, recipes) = pack_wire::catalog(&plan(), None, &[]).unwrap();
    st.block_table = pack_wire::open(
        &plan(),
        &mut MemoryStore::default(),
        &items,
        (&st.block_names, &reg),
        1,
        0,
    )
    .unwrap()
    .1;
    st.chests = ChestHost::new(items.clone());
    st.players = Players::new(items, recipes);
    st.factory = Some(host);
    st.sync_factory().unwrap();
    st
}

pub(super) fn step(st: &mut AuthorityState) {
    st.step_world().unwrap();
    st.step_factory().unwrap();
}

fn spawn(st: &mut AuthorityState, x: i32, item: u32, count: u32, delay: u32) {
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 77,
            op: rev + 1,
            expected_revision: rev,
            payload: format!("spawn {x} 1500 1500 0 0 0 {item} {count} {delay}").into_bytes(),
        })
        .unwrap();
}

fn drops(st: &AuthorityState) -> &DropsSnapshot {
    st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1
}
fn count(st: &AuthorityState, pos: [i32; 3]) -> u32 {
    st.chests.containers.get(pos).map_or(0, |c| c.total())
}
fn sample(st: &mut AuthorityState, free: u32) {
    let item = st.chests.items().id("copper_ore").unwrap();
    let mut slots = vec![Some(ItemStack::new(item, 64)); 27];
    slots[0] = Some(ItemStack::new(item, 64 - free));
    st.chests.containers.set_slots(A, slots);
}

#[test]
fn order_capacity_and_shared_drop() {
    let mut st = server(&[B, A], 50, 1);
    sample(&mut st, 1);
    let before = crate::authority::roster::roster_snapshot(&mut st).revision;
    spawn(&mut st, 1300, 0, 5, 0);
    spawn(&mut st, 5500, 1, 2, 0);
    spawn(&mut st, 12500, 1, 7, 0);
    for _ in 0..9 {
        step(&mut st);
    }
    assert_eq!(drops(&st).total_picked, 0);
    step(&mut st);
    assert_eq!((count(&st, A), count(&st, B)), (27 * 64, 6));
    assert_eq!((drops(&st).total_picked, drops(&st).drop_count), (7, 1));
    assert_eq!(drops(&st).drops[0].count, 7);
    assert_eq!(st.chests.rev(), 2);
    assert_eq!(
        crate::authority::roster::roster_snapshot(&mut st).revision,
        before + 2
    );
    for _ in 0..10 {
        step(&mut st);
    }
    assert_eq!(
        crate::authority::roster::roster_snapshot(&mut st).revision,
        before + 2,
        "空拍不刷窗口"
    );
}

#[test]
fn card_and_batch_replay_after_physics_merge() {
    let dir = tempfile::tempdir().unwrap();
    let initial = || {
        let mut st = server(&[A], 50, 1);
        sample(&mut st, 11);
        spawn(&mut st, 1300, 0, 3, 0);
        spawn(&mut st, 1370, 0, 2, 0);
        spawn(&mut st, 4500, 0, 4, 0);
        spawn(&mut st, 5500, 1, 7, 0);
        st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
        st
    };
    let mut live = initial();
    live.apply_card((PlayerId(8), OpId(5), 0, Digest(11)), A, SNAPSHOT_CARD)
        .unwrap();
    for _ in 0..10 {
        step(&mut live);
    }
    assert_eq!((drops(&live).total_picked, drops(&live).drop_count), (9, 1));
    assert_eq!(count(&live, A), 27 * 64 - 2);
    let expected = drops(&live).drops.clone();
    drop(live);
    let mut back = initial();
    let out = recover(&mut back, 0).unwrap();
    assert_eq!(out.redone, 2, "一次设卡，两笔吸入合为一次落盘");
    assert_eq!(drops(&back).drops, expected);
    assert_eq!(count(&back, A), 27 * 64 - 2);
    assert_eq!(
        back.factory.as_ref().unwrap().state.vacuum.next_due_ms(),
        Some(1000)
    );
    for _ in 0..20 {
        step(&mut back);
    }
    assert_eq!(drops(&back).total_picked, 9);
    spawn(&mut back, 1200, 0, 3, 0);
    for _ in 0..9 {
        step(&mut back);
    }
    assert_eq!(count(&back, A), 27 * 64 - 2);
    step(&mut back);
    assert_eq!((count(&back, A), drops(&back).total_picked), (27 * 64, 11));
    assert_eq!(drops(&back).drops.iter().map(|p| p.count).sum::<u32>(), 8);
}

#[test]
fn exact_pulse_between_ticks_and_on_boundaries() {
    for (dt, n) in [(50, 1), (100, 4), (125, 2), (200, 1), (500, 2), (1000, 3)] {
        let dir = tempfile::tempdir().unwrap();
        let initial = || {
            let mut st = server(&[A], dt, n);
            spawn(&mut st, 1200, 0, 2, 500);
            spawn(&mut st, 4500, 1, 7, 550);
            st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
            st
        };
        let mut st = initial();
        while st.world.now_ms() < 500 {
            step(&mut st);
        }
        if dt <= 500 {
            assert_eq!(count(&st, A), 2, "{dt}ms 只能拿到第一堆");
        }
        while st.world.now_ms() < 1000 {
            step(&mut st);
        }
        assert_eq!(count(&st, A), 9, "{dt}ms 两拍全部拿到");
        assert_eq!(st.chests.rev(), 2);
        drop(st);
        let mut back = initial();
        let out = recover(&mut back, 0).unwrap();
        assert_eq!(out.redone, 2);
        assert_eq!((count(&back, A), drops(&back).drop_count), (9, 0));
    }
}

#[test]
fn save_and_reopen_keeps_deadline_filter_and_contents() {
    let dir = tempfile::tempdir().unwrap();
    let reg = registry();
    {
        let mut st = server(&[A], 50, 1);
        spawn(&mut st, 1200, 0, 2, 0);
        for _ in 0..14 {
            step(&mut st);
        }
        st.apply_card((PlayerId(8), OpId(5), 0, Digest(11)), A, SNAPSHOT_CARD)
            .unwrap();
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        store.begin_batch();
        st.factory.as_mut().unwrap().save(&mut store).unwrap();
        st.chests.stage_save(&mut store).unwrap();
        store.flush().unwrap();
    }
    let mut st = server(&[A], 50, 2);
    st.world.advance(700).unwrap();
    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    st.factory = FactoryHost::for_plan(&plan(), &reg, (1, 700), &mut store).unwrap();
    st.chests =
        ChestHost::load(&mut store, st.chests.items().clone(), &Default::default()).unwrap();
    st.sync_factory().unwrap();
    assert_eq!(
        st.factory.as_ref().unwrap().state.vacuum.next_due_ms(),
        Some(1000)
    );
    spawn(&mut st, 1200, 0, 3, 0);
    spawn(&mut st, 5500, 1, 4, 0);
    for _ in 0..5 {
        step(&mut st);
    }
    assert_eq!(count(&st, A), 2);
    step(&mut st);
    assert_eq!((count(&st, A), drops(&st).drop_count), (5, 1));
    st.apply_card((PlayerId(8), OpId(6), 0, Digest(13)), A, SNAPSHOT_CARD)
        .unwrap();
    for _ in 0..10 {
        step(&mut st);
    }
    assert_eq!((count(&st, A), drops(&st).drop_count), (9, 0));
}

#[test]
fn moving_pile_is_still_inside_at_500ms_but_outside_at_600ms() {
    for (dt, threads) in [(50, 1), (200, 4), (1000, 2)] {
        let mut st = server(&[A], dt, threads);
        st.world
            .submit(RawCmd {
                target: DROPS_ID.into(),
                player: 77,
                op: 1,
                expected_revision: st.world.revision(DROPS_ID).unwrap(),
                payload: b"spawn 3500 5000 1500 10000 0 0 0 5 500".to_vec(),
            })
            .unwrap();
        while st.world.now_ms() < 500 {
            step(&mut st);
        }
        assert_eq!((count(&st, A), drops(&st).drop_count), (5, 0));
    }
}
