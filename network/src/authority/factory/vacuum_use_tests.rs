//! 走和联机相同的票据、会话、放置与交互入口，检查名单、原位拆换和重试。
use super::vacuum_tests::{server, step};
use crate::authority::{
    command::{AuthorityCommand, CommandReceipt, LOOK_NONE},
    exec::execute_command,
    grants::hash_ticket,
    handoff::HandoffLog,
    handoff_replay::recover,
    state::AuthorityState,
};
use mw_factory_host::{SNAPSHOT_CARD, VACUUM_BLOCK};
use mw_session::{OpId, PlayerId};
use mw_world::ChunkPos;

const ME: PlayerId = PlayerId(13);
const KEY: [u8; 32] = [42; 32];
const POS: [i32; 3] = [2, 1, 1];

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

#[test]
fn place_card_break_and_rebuild_in_one_tick() {
    let dir = tempfile::tempdir().unwrap();
    let initial = || {
        let mut st = server(&[], 50, 1);
        st.grants
            .grant(hash_ticket(&KEY), ME, 1, ChunkPos::new(0, 0, 0))
            .unwrap();
        st.players.admit(ME, None, [1.5, 1.0, 1.5], 0);
        st.players.give(ME, SNAPSHOT_CARD, 1, 0).unwrap();
        // 拆除产物先掉在地上（400 ms 延迟），同刻重建需备用第二台吸物箱。
        st.players.give(ME, "chest_vacuum", 2, 0).unwrap();
        st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
        st
    };
    let mut st = initial();
    let place = AuthorityCommand::PlaceBlock {
        pos: POS,
        block: VACUUM_BLOCK.into(),
    };
    send(&mut st, 1, &place).unwrap();
    assert_eq!(st.chests.containers.get(POS).unwrap().slots().len(), 27);
    let use_card = AuthorityCommand::Use {
        pos: POS,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    let receipt = send(&mut st, 2, &use_card).unwrap();
    assert_eq!(receipt, send(&mut st, 2, &use_card).unwrap());
    assert_eq!(
        st.factory.as_ref().unwrap().state.vacuum.allow(POS),
        Some([].as_slice())
    );
    step(&mut st);
    send(
        &mut st,
        3,
        &AuthorityCommand::Break {
            pos: POS,
            face: 2,
            expect_chunk_rev: 0,
        },
    )
    .unwrap();
    assert!(st.chests.containers.get(POS).is_none());
    assert!(!st.factory.as_ref().unwrap().state.vacuum.contains(POS));
    let (_, dsnap) = st
        .world
        .snapshot_of::<mw_mod_drops::DropsSnapshot>(mw_mod_drops::DROPS_ID)
        .unwrap();
    assert_eq!(dsnap.drops.len(), 1, "拆除的吸物箱应先掉在地上");
    send(&mut st, 4, &place).unwrap();
    step(&mut st);
    let site = &st.factory.as_ref().unwrap().state.vacuum;
    assert_eq!(site.next_due_ms(), Some(550));
    assert_eq!(site.allow(POS), None);
    drop(st);
    let mut back = initial();
    assert_eq!(recover(&mut back, 0).unwrap().redone, 4);
    let site = &back.factory.as_ref().unwrap().state.vacuum;
    assert_eq!(site.next_due_ms(), Some(550));
    assert_eq!(site.allow(POS), None);
    assert_eq!(back.chests.containers.get(POS).unwrap().slots().len(), 27);
}
