//! 同频箱与随身袋命令往返、未授权请求和带玩家差量的日志重放。
use super::*;
use crate::authority::factory::domain_tests::host_state_with;
use crate::authority::factory_query::answer;
use crate::authority::grants::hash_ticket;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use mw_factory_host::frequency::{FrequencyWindow, DATA_KEY, HAND};

const CHEST: [i32; 3] = [POS.x, POS.y, POS.z];
const TICKET: [u8; 32] = [3; 32];

fn setup() -> AuthorityState {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let host = FactoryHost::open(&registry(), items, &recipes, 1, None, 0).unwrap();
    let mut st = host_state_with(Some(host), &[("base:freq_chest", POS)]);
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    st.players.admit(ME, None, [1.5, 1., 1.5], 0);
    st.players.give(ME, "freq_pouch", 2, 0).unwrap();
    st.players.give(ME, "copper_ore", 12, 0).unwrap();
    st.sync_factory().unwrap();
    st.grants
        .grant(hash_ticket(&TICKET), ME, 1, POS.chunk())
        .unwrap();
    st
}

fn apply(st: &mut AuthorityState, seq: u64, pos: [i32; 3], spec: &str) -> anyhow::Result<()> {
    let request = AuthorityCommand::Factory {
        pos,
        kind: 6,
        item: spec.into(),
        count: 1,
        expect_rev: 0,
    };
    let c = AuthorityCommand::decode(&request.encode()?)?;
    send(st, seq, &c)?;
    Ok(())
}

fn window(st: &AuthorityState, pos: [i32; 3]) -> FrequencyWindow {
    let bytes = answer(st, &TICKET, pos).unwrap().data.unwrap();
    FrequencyWindow::decode(&bytes).unwrap()
}

fn check(st: &AuthorityState) {
    // 十二件带在身上，存入九件，远程取四件。两份袋只有手持的那一份被改写。
    assert_eq!(in_bag(st), 7);
    let inv = st.players.core(ME).unwrap().active();
    let held = inv.held().unwrap();
    assert_eq!(held.count, 1);
    assert_eq!(inv.inv.count(held.item), 2);
    // 999 = 3 * 256 + 231。
    assert_eq!(
        st.players.registry().entry(held, DATA_KEY).unwrap(),
        [1, 231, 3, 15]
    );
    assert_eq!(
        window(st, CHEST).stock,
        Some(vec![("copper_ore".into(), 5)])
    );
    assert_eq!(window(st, HAND).stock, None);
    assert_eq!(st.factory.as_ref().unwrap().rev(), 6);
}

#[test]
fn frequency_commands_replay_both_domains_in_order() {
    let mut st = setup();
    let dir = tempfile::tempdir().unwrap();
    st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    for (i, (pos, spec)) in [
        (CHEST, "freq:pair:999"),
        (CHEST, "freq:put:999:copper_ore:9"),
        (HAND, "freq:tune:999"),
        (HAND, "freq:open:999"),
        (HAND, "freq:take:999:copper_ore:4"),
        (HAND, "freq:close:999"),
    ]
    .into_iter()
    .enumerate()
    {
        apply(&mut st, i as u64 + 1, pos, spec).unwrap();
        if i == 2 {
            assert_eq!(window(&st, HAND).stock, None);
        }
        if i == 3 {
            st.sessions.resume(ME, 1, 0, 0, 0).unwrap();
            assert!(matches!(
                st.sessions.submit(ME, OpId(4), Digest(4)),
                Ok(Admit::Replay(_))
            ));
            st.sessions.disconnected(ME, 0);
            assert_eq!(window(&st, HAND).charge, Some(15));
            assert_eq!(
                window(&st, HAND).stock,
                Some(vec![("copper_ore".into(), 9)])
            );
        }
    }
    check(&st);
    let mut replay = setup();
    replay.handoff = st.handoff.take();
    assert_eq!(recover(&mut replay, 0).unwrap().redone, 6);
    check(&replay);
}

#[test]
fn frequency_cannot_spoof_payment_or_open_another_players_stock() {
    let mut st = setup();
    apply(&mut st, 1, CHEST, "freq:pair:1").unwrap();
    apply(&mut st, 2, HAND, "freq:tune:2").unwrap();
    for (i, (at, spec)) in [
        (HAND, "freq:tune:0"),
        (HAND, "freq:tune:1000"),
        (HAND, "freq:open:2"),
        (HAND, "freq:open:1"),
        (HAND, "freq:put:1:copper_ore:1"),
        (HAND, "freq:pair:1"),
        (CHEST, "freq:put:1:copper_ore:13"),
        (CHEST, "freq!7:0:16:freq:open:1"),
        (CHEST, "base:freq!7:0:16:freq:open:1"),
        ([2, 1, 4], "freq:pair:1"),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(apply(&mut st, i as u64 + 3, at, spec).is_err(), "{spec}");
    }
    assert_eq!(in_bag(&st), 12);
    assert_eq!(window(&st, HAND).charge, Some(16));
    assert_eq!(window(&st, CHEST).stock, Some(vec![]));
    assert_eq!(st.factory.as_ref().unwrap().rev(), 2);
    st.players.admit(PlayerId(8), None, [1.5, 1., 1.5], 0);
    let other = [4; 32];
    st.grants
        .grant(hash_ticket(&other), PlayerId(8), 1, POS.chunk())
        .unwrap();
    assert!(answer(&st, &other, CHEST).unwrap().data.is_none());
    assert!(answer(&st, &other, HAND).unwrap().data.is_none());
    assert!(answer(&st, &[5; 32], HAND).is_err());
}

#[test]
fn frequency_physical_window_cannot_bypass_range_even_for_the_owner() {
    let mut st = setup();
    apply(&mut st, 1, CHEST, "freq:pair:314").unwrap();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    st.players.admit(ME, None, [14., 1., 1.5], 0);
    st.players.give(ME, "freq_pouch", 1, 0).unwrap();
    assert!(answer(&st, &TICKET, CHEST).unwrap().data.is_none());
    assert!(apply(&mut st, 2, CHEST, "freq:pair:315").is_err());
    apply(&mut st, 3, HAND, "freq:tune:314").unwrap();
    assert!(window(&st, HAND).stock.is_none());
    apply(&mut st, 4, HAND, "freq:open:314").unwrap();
    assert_eq!(window(&st, HAND).stock, Some(vec![]));
}

fn open_and_deposit(st: &mut AuthorityState) {
    apply(st, 1, CHEST, "freq:pair:314").unwrap();
    apply(st, 2, HAND, "freq:tune:314").unwrap();
    apply(st, 3, HAND, "freq:open:314").unwrap();
    apply(st, 4, HAND, "freq:put:314:copper_ore:4").unwrap();
    assert_eq!(window(st, HAND).stock, Some(vec![("copper_ore".into(), 4)]));
}

#[test]
fn frequency_close_after_switching_slots_still_revokes_the_paid_window() {
    use mw_mod_player::{InvKind, InvOp, Op};
    let mut st = setup();
    open_and_deposit(&mut st);
    let select = |st: &mut AuthorityState, slot| {
        let op = Op::Inv(InvOp {
            kind: InvKind::Select,
            slot,
            slot2: 0,
            button: 0,
        });
        let stage = st.players.plan(ME, op, None).unwrap();
        st.players.commit_player(ME, stage, 0);
    };
    let original = st.players.core(ME).unwrap().active().selected as u16;
    select(&mut st, 8);
    assert!(apply(&mut st, 5, HAND, "freq:close:315").is_err());
    apply(&mut st, 6, HAND, "freq:close:314").unwrap();
    select(&mut st, original);
    assert_eq!(window(&st, HAND).stock, None);
    assert_eq!(window(&st, HAND).charge, Some(15));
    assert!(apply(&mut st, 7, HAND, "freq:take:314:copper_ore:1").is_err());
    apply(&mut st, 8, HAND, "freq:open:314").unwrap();
    assert_eq!(window(&st, HAND).charge, Some(14));
}

#[test]
fn frequency_leave_and_replay_keep_the_charge_and_goods_but_close_the_window() {
    let mut st = setup();
    let dir = tempfile::tempdir().unwrap();
    st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    open_and_deposit(&mut st);

    // 未发关窗命令就中断。离场和重放都应清掉临时许可，重放的最后一笔存入仍须落账。
    st.leave(ME);
    let mut replay = setup();
    replay.handoff = st.handoff.take();
    assert_eq!(recover(&mut replay, 0).unwrap().redone, 4);
    for state in [&st, &replay] {
        let pouch = window(state, HAND);
        assert!(pouch.paired);
        assert_eq!(pouch.charge, Some(15));
        assert_eq!(pouch.stock, None);
        assert_eq!(in_bag(state), 8);
        assert_eq!(
            window(state, CHEST).stock,
            Some(vec![("copper_ore".into(), 4)])
        );
    }
    assert!(apply(&mut st, 5, HAND, "freq:take:314:copper_ore:1").is_err());
}

fn replace(st: &mut AuthorityState, seq: u64, block: &str) {
    use crate::authority::exec_srv::execute_server_command;
    use crate::authority::srv_cmd::ServerCommand;
    let cmd = ServerCommand::SetBlock {
        pos: CHEST,
        block: block.into(),
    };
    let line = format!("/setblock 2 1 1 {block}");
    execute_server_command(st, &TICKET, OpId(seq), &line, &cmd).unwrap();
}

fn published_chest() -> AuthorityState {
    use crate::authority::grants::CommandPerm;
    use crate::authority::state::refresh_publications;
    let mut st = setup();
    st.grants.grant_command(ME, CommandPerm::SetBlock);
    // 重放地形命令前要有已发布的区块。把同一方块提交一次，作为两边相同的起点。
    replace(&mut st, 1, "base:freq_chest");
    refresh_publications(&mut st).unwrap();
    st
}

#[test]
fn frequency_replacing_the_last_chest_twice_before_a_tick_revokes_access_even_on_replay() {
    let mut st = published_chest();
    let dir = tempfile::tempdir().unwrap();
    st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    open_and_deposit(&mut st);
    replace(&mut st, 2, "base:crusher");
    assert!(!window(&st, HAND).paired);
    assert!(answer(&st, &TICKET, CHEST).unwrap().data.is_none());
    replace(&mut st, 3, "base:freq_chest");
    // 两次改格之间没有 Tick，工厂镜像前后看到同一个方块，不能让新箱继承旧配对。
    let mut replay = published_chest();
    replay.handoff = st.handoff.take();
    assert_eq!(recover(&mut replay, 0).unwrap().redone, 6);
    for state in [&st, &replay] {
        assert_eq!(window(state, CHEST).code, 0);
        assert!(!window(state, HAND).paired);
        assert_eq!(window(state, HAND).stock, None);
    }
    assert!(apply(&mut st, 5, HAND, "freq:open:314").is_err());
    apply(&mut st, 6, CHEST, "freq:pair:314").unwrap();
    assert_eq!(
        window(&st, CHEST).stock,
        Some(vec![("copper_ore".into(), 4)])
    );
    assert!(apply(&mut st, 7, HAND, "freq:take:314:copper_ore:1").is_err());
}
