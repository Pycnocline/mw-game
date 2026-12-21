//! 实际命令、存档后的玩家差量和工厂差量按原顺序重放。

use super::*;
use crate::authority::factory::domain_tests::host_state_with;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use mw_mod_factory::PROGRAM_KEY;

const TARGET: BlockPos = BlockPos::new(2, 1, 3);
const DISK: &str = "dispatch_disk";

fn setup(item: &str, n: u32) -> AuthorityState {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let host = FactoryHost::open(&registry(), items, &recipes, 1, None, 0).unwrap();
    let mut st = host_state_with(
        Some(host),
        &[("base:route_node", POS), ("base:route_desk_block", TARGET)],
    );
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    st.players.admit(ME, None, [1.5, 1.0, 1.5], 0);
    st.players.give(ME, item, n, 0).unwrap();
    st.sync_factory().unwrap();
    st
}

fn configure(st: &mut AuthorityState, op: u64, at: BlockPos, spec: &str) -> anyhow::Result<u64> {
    let c = AuthorityCommand::Factory {
        pos: [at.x, at.y, at.z],
        kind: Kind::Configure.code(),
        item: spec.into(),
        count: 1,
        expect_rev: 0,
    };
    let decoded = AuthorityCommand::decode(&c.encode()?)?;
    Ok(send(st, op, &decoded)?.revision)
}

#[test]
fn stale_copy_does_not_overwrite_an_occupied_disk_slot() {
    let mut st = setup(DISK, 2);
    for (i, spec) in [
        "route:add:desk",
        "disk:write",
        "disk:copy:1",
        "route:clear",
        "disk:write",
    ]
    .into_iter()
    .enumerate()
    {
        configure(&mut st, i as u64 + 1, POS, spec).unwrap();
    }
    // 手持盘已重写为空节点程序。旧复制命令不能抹掉目标盘的请求台。
    let rev = st.players.rev(ME);
    assert!(configure(&mut st, 6, POS, "disk:copy:1").is_err());
    assert_eq!(st.players.rev(ME), rev);
    assert_eq!(st.factory.as_ref().unwrap().rev(), 2);
    let items = st.players.registry();
    let inv = &st.players.core(ME).unwrap().active().inv;
    assert_eq!(inv.count(items.id(DISK).unwrap()), 2);
    assert_eq!(
        items.entry(inv.get(1).unwrap(), PROGRAM_KEY).unwrap(),
        b"mw-route-program 1\nroute:kits:0\nroute:add:desk"
    );
}

fn check_disks(st: &AuthorityState) {
    let items = st.players.registry();
    let inv = &st.players.core(ME).unwrap().active().inv;
    assert_eq!(inv.count(items.id(DISK).unwrap()), 2);
    for i in 0..2 {
        let stack = inv.get(i).unwrap();
        assert_eq!(stack.count, 1);
        assert_eq!(
            items.entry(stack, PROGRAM_KEY).unwrap(),
            b"mw-route-program 1\nroute:kits:0\nroute:add:desk"
        );
    }
    let host = st.factory.as_ref().unwrap();
    assert_eq!(host.rev(), 4);
    assert_eq!(
        host.state.industry.config_of(TARGET),
        ["route:kits:0", "route:add:desk"]
    );
}

#[test]
fn disk_write_copy_and_load_replay_across_player_and_factory_domains() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = setup(DISK, 2);
    st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    for (i, (pos, action, rev)) in [
        (POS, "route:add:desk", 1),
        (POS, "route:order:copper_dust:4", 2),
        (POS, "disk:write", 2),
        (POS, "disk:copy:1", 2),
        (TARGET, "route:add:sweep", 3),
        (TARGET, "disk:load", 4),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            configure(&mut st, i as u64 + 1, pos, action).unwrap(),
            rev,
            "{action}"
        );
    }
    check_disks(&st);
    let mut replay = setup(DISK, 2);
    replay.handoff = st.handoff.take();
    assert_eq!(recover(&mut replay, 0).unwrap().redone, 6);
    check_disks(&replay);
}

#[test]
fn blank_disk_wrong_slot_and_client_supplied_program_do_not_change_the_node() {
    let mut st = setup(DISK, 1);
    for (i, spec) in [
        "disk:load",
        "disk:copy:0",
        "disk:copy:9",
        "mw-route-program 1",
        "base:mw-route-program 1",
    ]
    .into_iter()
    .enumerate()
    {
        assert!(configure(&mut st, i as u64 + 1, POS, spec).is_err());
    }
    assert_eq!(st.factory.as_ref().unwrap().rev(), 0);
    assert!(st
        .players
        .core(ME)
        .unwrap()
        .active()
        .held()
        .unwrap()
        .data
        .is_none());
}

const REMOTE: &str = "route_remote_orderer";
const ORDER: &str = "remote:order:copper_dust:4";

fn stand(st: &mut AuthorityState, feet: [f64; 3]) {
    let mut core = st.players.core(ME).unwrap().clone();
    core.pose.pos = feet;
    st.players.state.insert(ME.0, core, 0);
}

fn check_remote(st: &AuthorityState) {
    let items = st.players.registry();
    let inv = &st.players.core(ME).unwrap().active().inv;
    assert_eq!(inv.count(items.id(REMOTE).unwrap()), 2);
    let bound = inv.get(0).unwrap();
    assert_eq!(bound.count, 1);
    assert_eq!(
        items.entry(bound, "route.desk").unwrap(),
        [2, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]
    );
    let spare = inv.get(1).unwrap();
    assert_eq!(spare.count, 1);
    assert!(spare.data.is_none());
    let host = st.factory.as_ref().unwrap();
    assert_eq!(host.rev(), 3);
    assert_eq!(
        host.state.industry.config_of(POS),
        [
            "route:kits:0",
            "route:add:desk",
            "route:order:copper_dust:8"
        ]
    );
}

#[test]
fn remote_order_journal_replays_only_the_approved_orders_and_one_binding() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = setup(REMOTE, 2);
    st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    assert_eq!(configure(&mut st, 1, POS, "route:add:desk").unwrap(), 1);
    assert_eq!(configure(&mut st, 2, POS, "remote:bind").unwrap(), 1);
    // 台中心 (2.5, 1.5)，水平 64 格整。高度和普通触达不限制手持订单。
    stand(&mut st, [66.5, 180.0, 1.5]);
    assert_eq!(configure(&mut st, 3, POS, ORDER).unwrap(), 2);
    assert_eq!(configure(&mut st, 4, POS, ORDER).unwrap(), 3);
    check_remote(&st);
    let mut replay = setup(REMOTE, 2);
    replay.handoff = st.handoff.take();
    assert_eq!(recover(&mut replay, 0).unwrap().redone, 4);
    check_remote(&replay);
}

#[test]
fn only_an_order_for_the_bound_live_desk_gets_the_zone_check() {
    let mut st = setup(REMOTE, 1);
    assert!(configure(&mut st, 1, POS, "remote:bind").is_err());
    assert!(configure(&mut st, 2, TARGET, ORDER).is_err());
    configure(&mut st, 3, POS, "route:add:desk").unwrap();
    configure(&mut st, 4, POS, "remote:bind").unwrap();
    assert!(configure(&mut st, 5, TARGET, ORDER).is_err());
    stand(&mut st, [66.501, 1.0, 1.5]);
    assert!(configure(&mut st, 6, POS, ORDER).is_err());
    stand(&mut st, [20.0, 1.0, 1.5]);
    for (i, spec) in [
        "route:clear",
        "remote:bind",
        "route:order:copper_dust:4",
        "remote:order:copper_dust:0",
        "remote:order:invalid_item_key:1",
        "remote:order:copper_dust:2:route:clear",
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            configure(&mut st, i as u64 + 7, POS, spec).is_err(),
            "{spec}"
        );
    }
    stand(&mut st, [1.5, 1.0, 1.5]);
    configure(&mut st, 13, POS, "route:del:0").unwrap();
    assert!(configure(&mut st, 14, POS, ORDER).is_err());
    configure(&mut st, 15, TARGET, "remote:bind").unwrap();
    assert_eq!(configure(&mut st, 16, TARGET, ORDER).unwrap(), 3);
    let mut wrong = setup(DISK, 1);
    assert!(configure(&mut wrong, 1, TARGET, "remote:bind").is_err());
    assert!(configure(&mut wrong, 2, TARGET, ORDER).is_err());
}
