//! 崩溃重放里的工厂钟：记录前先推进，末尾推进到最晚的记录或心跳，只前进。

use super::domain_tests::{host_state, host_with_crusher, ore_in_machine, registry};
use crate::authority::handoff::{AppliedOp, HandoffLog, Ledger};
use crate::authority::handoff_replay::recover;
use mw_journal::{DomainStage, Handoff};
use mw_session::Digest;

#[test]
fn replay_advances_the_factory_to_the_last_heartbeat() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut st = host_state(Some(host_with_crusher(&reg, None)));
    let mut log = HandoffLog::open(dir.path()).unwrap();
    for now in [1000, 2000, 3000] {
        log.beat(now).unwrap();
    }
    st.handoff = Some(log);
    let out = recover(&mut st, 0).unwrap();
    assert_eq!(out.factory_ms, 3000);
    assert_eq!(st.factory.as_ref().unwrap().clock_ms(), 3000);
}

#[test]
fn a_logged_command_is_redone_and_the_clock_ends_at_the_later_heartbeat() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut logged = host_with_crusher(&reg, None);
    let stage = super::domain_tests::insert_stage(&logged, 4, None).unwrap();
    let part = logged.part(&stage).unwrap();
    let mut st = host_state(Some(host_with_crusher(&reg, None)));
    let mut log = HandoffLog::open(dir.path()).unwrap();
    log.applied(&AppliedOp {
        player: 1,
        op: 1,
        now_ms: 2500,
        ledger: Ledger::Command,
        digest: Digest(7),
        handoff: Handoff::None,
        pre: vec![(part.name.clone(), part.pre)],
        domains: vec![DomainStage {
            name: part.name.clone(),
            post_rev: part.post,
            stage: part.stage.clone(),
        }],
        receipt: &[],
    })
    .unwrap();
    log.beat(4000).unwrap();
    st.handoff = Some(log);
    let out = recover(&mut st, 0).unwrap();
    assert_eq!((out.redone, out.factory_ms), (1, 4000));
    let host = st.factory.as_mut().unwrap();
    assert_eq!((host.clock_ms(), ore_in_machine(host)), (4000, 4));
    logged.commit(&stage).unwrap();
}

#[test]
fn replay_never_moves_the_clock_back() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut host = host_with_crusher(&reg, None);
    host.step(
        &crate::authority::terrain::TerrainSnapshot {
            log: Default::default(),
            placements: 0,
            chunks: Default::default(),
        },
        &Default::default(),
        9000,
    )
    .unwrap();
    let mut st = host_state(Some(host));
    let mut log = HandoffLog::open(dir.path()).unwrap();
    log.beat(2000).unwrap();
    st.handoff = Some(log);
    recover(&mut st, 0).unwrap();
    assert_eq!(st.factory.as_ref().unwrap().clock_ms(), 9000);
}
