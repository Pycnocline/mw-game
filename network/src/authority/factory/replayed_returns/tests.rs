//! 工厂退货与吸物箱共用同一掉落域，跨崩溃、休眠和存档边界核对物品守恒。

use super::*;
use crate::authority::factory::domain_tests::{plan, registry};
use crate::authority::factory::vacuum_tests::{server, step};
use crate::authority::{handoff::HandoffLog, handoff_replay::recover, state::refresh_publications};
use mw_save::{ChunkStore, DirStore};
use mw_world::AIR;

const BOX: [i32; 3] = [2, 1, 1];
const MACHINE: BlockPos = BlockPos::new(3, 1, 1);

fn drops(st: &AuthorityState) -> &DropsSnapshot {
    st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1
}

fn verify(st: &AuthorityState, count: u32) {
    assert_eq!(drops(st).total_spawned, u64::from(count));
    assert_eq!(drops(st).total_picked, u64::from(count));
    assert!(drops(st).drops.is_empty());
    assert!(st.factory.as_ref().unwrap().pending.is_empty());
    assert_eq!(st.chests.containers.get(BOX).unwrap().total(), count);
}

#[test]
fn break_then_vacuum_replays_without_another_spawn() {
    let dir = tempfile::tempdir().unwrap();
    let other = MACHINE.offset([1, 0, 0]);
    let initial = || {
        let mut st = server(&[BOX], 50, 1);
        let block = st.block_table.id("base:crusher").unwrap();
        st.land_block_edits(vec![(MACHINE, block), (other, block)]);
        refresh_publications(&mut st).unwrap();
        st.sync_factory().unwrap();
        let ind = &mut st.factory.as_mut().unwrap().state.industry;
        let ore = ind.items().id("copper_ore").unwrap().0;
        ind.with_machine(MACHINE, |m| m.input.insert(ore, 7))
            .unwrap();
        ind.with_machine(other, |m| m.input.insert(ore, 5)).unwrap();
        st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
        st
    };
    let mut live = initial();
    live.land_block_edits(vec![(MACHINE, AIR)]);
    for _ in 0..10 {
        step(&mut live);
    }
    verify(&live, 7);
    // 掉落域清理最后一次拾取通知后休眠，再拆另一台机器，不应把空闲期算作物理刻。
    for _ in 0..13 {
        step(&mut live);
    }
    live.land_block_edits(vec![(other, AIR)]);
    for _ in 0..7 {
        step(&mut live);
    }
    verify(&live, 12);
    drop(live);

    let mut back = initial();
    assert_eq!(
        recover(&mut back, 0).unwrap().redone,
        6,
        "两次拆机、落地、吸入"
    );
    verify(&back, 12);
    for _ in 0..20 {
        step(&mut back);
    }
    verify(&back, 12);
}

#[test]
fn only_the_logged_pile_leaves_the_queue_and_replay_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let initial = || {
        let mut st = server(&[BOX], 50, 1);
        st.factory
            .as_mut()
            .unwrap()
            .pending
            .push_back(([3, 1, 1], "copper_ore".into(), 70));
        st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
        st
    };
    let mut live = initial();
    step(&mut live);
    drop(live);

    let mut mismatch = initial();
    mismatch.factory.as_mut().unwrap().pending[0].1 = "iron_ore".into();
    let err = recover(&mut mismatch, 0).unwrap_err();
    assert!(err.to_string().contains("factory return disagrees"));
    assert_eq!(drops(&mismatch).total_spawned, 0);
    assert_eq!(mismatch.factory.as_ref().unwrap().pending[0].2, 70);
    drop(mismatch);

    let mut back = initial();
    assert_eq!(recover(&mut back, 0).unwrap().redone, 1);
    assert_eq!(recover(&mut back, 0).unwrap().skipped, 1);
    assert_eq!(drops(&back).total_spawned, 64);
    assert_eq!(back.factory.as_ref().unwrap().pending[0].2, 6);
    for _ in 0..10 {
        step(&mut back);
    }
    verify(&back, 70);
    drop(back);
    let mut again = initial();
    assert_eq!(recover(&mut again, 0).unwrap().redone, 3);
    verify(&again, 70);
}

#[test]
fn pending_returns_survive_a_save_between_piles() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut live = server(&[], 50, 1);
    live.factory.as_mut().unwrap().pending.extend([
        ([4, 1, 1], "missing".into(), 1),
        ([3, 1, 1], "copper_ore".into(), 70),
    ]);
    step(&mut live);
    assert_eq!(drops(&live).total_spawned, 64);
    let host = live.factory.as_mut().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    store.begin_batch();
    host.save(&mut store).unwrap();
    store.flush().unwrap();
    let raw = store.read_state(QUEUE).unwrap().unwrap();
    for n in 0..raw.len() {
        assert!(host.read_returns(&raw[..n]).is_err());
    }
    drop(store);
    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    let back = FactoryHost::for_plan(&plan(), &reg, (1, 50), &mut store)
        .unwrap()
        .unwrap();
    assert_eq!(back.pending, host.pending);
    assert_eq!(back.pending[0].2, 1);
    assert_eq!(back.pending[1].2, 6);
}

#[test]
fn another_crash_after_the_world_clock_catches_up_preserves_other_drops() {
    let dir = tempfile::tempdir().unwrap();
    let initial = || {
        let mut st = server(&[BOX], 50, 1);
        st.world
            .submit(RawCmd {
                target: DROPS_ID.into(),
                player: 77,
                op: 1,
                expected_revision: st.world.revision(DROPS_ID).unwrap(),
                payload: b"spawn 13000 1500 1500 0 0 0 1 1 0".to_vec(),
            })
            .unwrap();
        st.factory
            .as_mut()
            .unwrap()
            .pending
            .push_back(([3, 1, 1], "copper_ore".into(), 7));
        st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
        st
    };
    let mut live = initial();
    step(&mut live);
    drop(live);
    let mut back = initial();
    assert_eq!(recover(&mut back, 0).unwrap().redone, 1);
    // 工厂已到 50 毫秒，但世界钟回到 0。余下的远处掉落应再走完整的 500 毫秒。
    for _ in 0..10 {
        step(&mut back);
    }
    let expected = drops(&back).drops.clone();
    assert_eq!(expected.len(), 1);
    assert_eq!(back.chests.containers.get(BOX).unwrap().total(), 7);
    drop(back);
    let mut again = initial();
    assert_eq!(recover(&mut again, 0).unwrap().redone, 2);
    assert_eq!(drops(&again).drops, expected);
}
