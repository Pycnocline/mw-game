//! 网页下单：和终端命令同一套规则，没有权限做不成，重启重放不多扣料。

use super::*;
use crate::authority::grants::CommandPerm;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::web::{Action, Job};
use std::sync::mpsc::channel;

fn run(st: &mut AuthorityState, n: u64, op: VaultOp) -> anyhow::Result<()> {
    let (reply, _wait) = channel();
    let job = Job {
        player: ME.0,
        action: Action::Vault { pos: TERM, op },
        reply,
        id: (1, n, n),
        claim: Default::default(),
    };
    st.run_web_job(&job).map(|_| ())
}

fn allow(st: &mut AuthorityState) {
    st.grants.grant_command(ME, CommandPerm::Web);
    st.grants
        .grant([7; 32], ME, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
}

fn orders(st: &mut AuthorityState) -> usize {
    let view = st.factory.as_mut().unwrap().vault_view(TERM, None);
    view.unwrap().orders.len()
}

#[test]
fn web_orders_need_permission_and_follow_the_terminal_rules() {
    let (_dir, mut st) = server();
    let refused = run(&mut st, 1, sticks(4)).unwrap_err();
    assert_eq!(refused.to_string(), "no_access");
    allow(&mut st);
    assert_eq!(
        run(&mut st, 2, sticks(1000)).unwrap_err().to_string(),
        "refused",
        "缺料和游戏里一样不能开工"
    );
    assert_eq!((planks(&mut st), orders(&mut st)), (8, 0));
    run(&mut st, 3, sticks(4)).unwrap();
    assert_eq!(orders(&mut st), 1);
    assert!(planks(&mut st) < 8);
}

#[test]
fn a_web_order_is_replayed_from_the_journal_exactly_once() {
    let journal = tempfile::tempdir().unwrap();
    let (_a, mut before) = server();
    allow(&mut before);
    before.handoff = Some(HandoffLog::open(journal.path()).unwrap());
    run(&mut before, 1, sticks(4)).unwrap();
    let left = planks(&mut before);

    let (_b, mut after) = server();
    after.handoff = before.handoff.take();
    recover(&mut after, 0).unwrap();
    assert_eq!((planks(&mut after), orders(&mut after)), (left, 1));
    assert_eq!(after.srv_world.web_done.len(), 1, "回执交还网关");
}
