//! 联机线缆钳：走票据、权限与使用命令，拆掉电缆并回到背包；重试与重放结果一致。
use super::vacuum_tests::{server, step};
use crate::authority::{
    command::{AuthorityCommand, CommandReceipt, LOOK_NONE},
    exec::execute_command,
    grants::hash_ticket,
    handoff::HandoffLog,
    handoff_replay::recover,
    state::AuthorityState,
};
use mw_session::{OpId, PlayerId};
use mw_world::ChunkPos;

const ME: PlayerId = PlayerId(13);
const KEY: [u8; 32] = [42; 32];
const POS: [i32; 3] = [2, 1, 1];
const FAR: [i32; 3] = [3, 1, 1];

fn send(
    st: &mut AuthorityState,
    op: u64,
    cmd: &AuthorityCommand,
) -> anyhow::Result<CommandReceipt> {
    let scope = st.dims.current(ME);
    execute_command(
        st,
        &KEY,
        OpId(op),
        &scope,
        &cmd.encode()?,
        cmd,
        cmd.chunk_pos(),
    )
}

/// 主手拿 `tool`，面前放两格电缆。
fn start(dir: &std::path::Path, tool: &str) -> AuthorityState {
    let mut st = server(&[], 50, 1);
    st.grants
        .grant(hash_ticket(&KEY), ME, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(ME, None, [1.5, 1.0, 1.5], 0);
    st.players.give(ME, tool, 1, 0).unwrap();
    st.players.give(ME, "cable_t0", 2, 0).unwrap();
    st.handoff = Some(HandoffLog::open(dir).unwrap());
    st
}

fn lay(st: &mut AuthorityState) {
    for (op, pos) in [(1, POS), (2, FAR)] {
        let block = "base:cable_t0".into();
        send(st, op, &AuthorityCommand::PlaceBlock { pos, block }).unwrap();
    }
    step(st);
}

fn use_at(pos: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::Use {
        pos,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    }
}

fn cables(st: &AuthorityState) -> usize {
    st.factory
        .as_ref()
        .unwrap()
        .state
        .industry
        .shop
        .factory
        .cables
        .len()
}

fn carried(st: &AuthorityState) -> u32 {
    count(st, "cable_t0")
}

fn count(st: &AuthorityState, item: &str) -> u32 {
    let id = st.players.registry().id(item).unwrap();
    let snap = st.players.snap(ME, None);
    let core = mw_mod_player::PlayerRead::core(&snap, ME.0).unwrap();
    core.active().inv.count(id)
}

fn ground_count(st: &AuthorityState, item: &str) -> u32 {
    let (_, snap) = st
        .world
        .snapshot_of::<mw_mod_drops::DropsSnapshot>(mw_mod_drops::DROPS_ID)
        .unwrap();
    let full = format!("base:{item}");
    snap.drops
        .iter()
        .filter(|d| {
            st.items
                .names()
                .get(d.item as usize)
                .is_some_and(|n| n == item || n == &full)
        })
        .map(|d| d.count)
        .sum()
}

#[test]
fn cutter_dismantles_once_and_replays() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = start(dir.path(), "cable_cutter");
    lay(&mut st);
    assert_eq!((cables(&st), carried(&st)), (2, 0));
    let receipt = send(&mut st, 3, &use_at(POS)).unwrap();
    assert_eq!(receipt, send(&mut st, 3, &use_at(POS)).unwrap());
    step(&mut st);
    assert_eq!((cables(&st), carried(&st)), (1, 0));
    assert_eq!(ground_count(&st, "cable_t0"), 1);
    drop(st);
    let mut back = start(dir.path(), "cable_cutter");
    assert_eq!(recover(&mut back, 0).unwrap().redone, 3);
    step(&mut back);
    assert_eq!((cables(&back), carried(&back)), (1, 0));
    assert_eq!(ground_count(&back, "cable_t0"), 1);
}

#[test]
fn mining_a_cable_follows_the_same_rules() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = start(dir.path(), "labeler");
    lay(&mut st);
    let mine = AuthorityCommand::Break {
        pos: POS,
        face: 2,
        expect_chunk_rev: 0,
    };
    send(&mut st, 3, &mine).unwrap();
    step(&mut st);
    assert_eq!((cables(&st), carried(&st)), (1, 0));
    assert_eq!(ground_count(&st, "cable_t0"), 1);
}

#[test]
fn another_tool_or_a_missing_grant_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = start(dir.path(), "labeler");
    lay(&mut st);
    assert!(send(&mut st, 3, &use_at(POS)).is_err());
    step(&mut st);
    assert_eq!((cables(&st), carried(&st)), (2, 0));

    let dir = tempfile::tempdir().unwrap();
    let mut st = start(dir.path(), "cable_cutter");
    lay(&mut st);
    let outside = [2, 1, mw_world::CHUNK_SIZE * 4];
    assert!(send(&mut st, 3, &use_at(outside)).is_err());
    st.grants = Default::default();
    assert!(send(&mut st, 4, &use_at(POS)).is_err());
    step(&mut st);
    assert_eq!((cables(&st), carried(&st)), (2, 0));
}

/// 工业线的机器、外壳和出入口：放得下就挖得掉，还得到同一件东西。
#[test]
fn placed_pack_blocks_can_be_mined_back() {
    for item in [
        "crusher_t2",
        "port_item_in",
        "cleanroom_panel",
        "plant_wall",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut st = start(dir.path(), "labeler");
        st.players.give(ME, item, 1, 0).unwrap();
        let held = |st: &AuthorityState| count(st, item);
        let block = format!("base:{item}");
        send(
            &mut st,
            1,
            &AuthorityCommand::PlaceBlock { pos: POS, block },
        )
        .unwrap();
        step(&mut st);
        assert_eq!(held(&st), 0, "{item} 没放下");
        let mine = AuthorityCommand::Break {
            pos: POS,
            face: 2,
            expect_chunk_rev: 0,
        };
        send(&mut st, 2, &mine).unwrap_or_else(|e| panic!("{item} 挖不掉：{e}"));
        step(&mut st);
        assert_eq!(held(&st), 0, "{item} 应先掉在地上");
        assert_eq!(ground_count(&st, item), 1, "{item} 未掉在地上");
    }
}
