//! 工厂窗口命令：编码、执行（放入机器、被拒不改状态）与回执修订。

use super::domain_tests::{host_with_crusher, ore_in_machine, plan, registry, POS};
use super::*;
use crate::authority::command::AuthorityCommand;
use crate::authority::exec_factory::run_factory_cmd;
use crate::authority::factory_query::MachineSnapshot;
use crate::authority::pack_wire;
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use mw_mod_factory::Kind;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::{Admit, Digest, OpId, Phase, PlayerId};
use mw_world::{BlockRegistry, Chunk, NameTable, AIR};
use std::sync::Arc;

pub(super) const ME: PlayerId = PlayerId(7);

pub(super) fn cmd(kind: Kind, item: &str, count: u32, expect_rev: u64) -> AuthorityCommand {
    AuthorityCommand::Factory {
        pos: [POS.x, POS.y, POS.z],
        kind: kind.code(),
        item: item.into(),
        count,
        expect_rev,
    }
}

/// 一个有工厂线、玩家站在机器旁、背包里有 `ore` 个铜矿的宿主。机器所在格在世界地形里是实心的，
/// 玩家的触达与视线核对才打得到它。
pub(super) fn state(ore: u32) -> AuthorityState {
    state_on(ore, mw_world::BlockId(1))
}

/// 同上，机器所在格放指定编号的方块。
pub(super) fn state_on(ore: u32, block: mw_world::BlockId) -> AuthorityState {
    let reg = registry();
    // 名字表要和工厂注册表同编号，否则重放时认不出机器方块。
    let names = Arc::new(NameTable::from_names(
        (0..=block.0)
            .map(|i| {
                reg.def(mw_world::BlockId(i))
                    .expect("编号连续")
                    .name
                    .to_string()
            })
            .collect(),
    ));
    let mut chunk = Chunk::filled(AIR);
    chunk.set(POS.local(), block);
    let mut set = ModuleSet::new();
    set.add(crate::authority::terrain::TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names,
        Arc::new(NameTable::from_names(vec!["base:copper_ore".to_owned()])),
        Default::default(),
        Default::default(),
    );
    st.factory = Some(host_with_crusher(&reg, None));
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    st.players.admit(ME, None, [1.5, 1.0, 1.5], 0);
    st.players.give(ME, "copper_ore", ore, 0).unwrap();
    st
}

pub(super) fn send(
    st: &mut AuthorityState,
    op: u64,
    c: &AuthorityCommand,
) -> anyhow::Result<crate::authority::command::CommandReceipt> {
    if matches!(st.sessions.phase(ME), Phase::Suspended { .. }) {
        st.sessions.resume(ME, 1, 0, 0, 0).unwrap();
    } else {
        st.sessions.secure_verified(ME);
        st.sessions.authenticated(ME, 1).unwrap();
    }
    let digest = Digest(op);
    assert!(matches!(
        st.sessions.submit(ME, OpId(op), digest),
        Ok(Admit::New)
    ));
    run_factory_cmd(st, &[0; 32], (ME, OpId(op), digest), c, 0)
}

fn in_bag(st: &AuthorityState) -> u32 {
    let reg = st.players.registry();
    let id = reg.id("copper_ore").unwrap();
    let inv = st.players.core(ME).unwrap().active();
    [&inv.inv, &inv.pack]
        .into_iter()
        .flat_map(|i| i.slots().iter().flatten())
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum()
}

#[test]
fn the_command_has_a_fixed_layout_and_rejects_bad_frames() {
    let c = cmd(Kind::Fuel, "coal", 5, 9);
    let bytes = c.encode().unwrap();
    assert_eq!(&bytes[..2], &[18, 1]);
    assert_eq!(bytes.len(), 2 + 12 + 8 + 4 + 2 + 4);
    assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), c);
    assert!(AuthorityCommand::decode(&[&bytes[..], &[0]].concat()).is_err());
    assert!(AuthorityCommand::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut unknown_kind = bytes.clone();
    unknown_kind[1] = 9;
    assert!(AuthorityCommand::decode(&unknown_kind).is_err());
    assert!(cmd(Kind::Insert, "coal", 0, 0).encode().is_ok());
    assert!(AuthorityCommand::decode(&cmd(Kind::Insert, "coal", 0, 0).encode().unwrap()).is_err());
    assert!(cmd(Kind::Insert, "", 1, 0).encode().is_err());
    // 需要机器所在区块的写权限，回执的区块就是机器所在区块。
    assert_eq!(c.grant_chunk(), Some(ChunkPos::new(0, 0, 0)));
}

#[test]
fn inserting_moves_goods_from_the_bag_into_the_machine_once() {
    let mut st = state(10);
    let receipt = send(&mut st, 1, &cmd(Kind::Insert, "copper_ore", 100, 0)).unwrap();
    let in_machine = ore_in_machine(st.factory.as_mut().unwrap());
    assert!(in_machine > 0 && in_machine <= 10, "按空位与背包截断");
    assert_eq!(in_bag(&st) + in_machine, 10, "一件不多一件不少");
    assert_eq!(receipt.revision, 1);
    assert_eq!(st.factory.as_ref().unwrap().rev(), 1);
}

#[test]
fn rejected_commands_change_nothing() {
    let mut st = state(10);
    // 未知物品、过期修订、没有机器的坐标。
    assert!(send(&mut st, 1, &cmd(Kind::Insert, "no_such_item", 1, 0)).is_err());
    assert!(send(&mut st, 2, &cmd(Kind::Insert, "copper_ore", 1, 5)).is_err());
    let elsewhere = AuthorityCommand::Factory {
        pos: [POS.x, POS.y, POS.z + 1],
        kind: Kind::Insert.code(),
        item: "copper_ore".into(),
        count: 1,
        expect_rev: 0,
    };
    assert!(send(&mut st, 3, &elsewhere).is_err());
    assert_eq!(in_bag(&st), 10);
    assert_eq!(ore_in_machine(st.factory.as_mut().unwrap()), 0);
    assert_eq!(st.factory.as_ref().unwrap().rev(), 0);
}

#[test]
fn the_window_shows_what_a_command_put_into_the_machine() {
    let mut st = state(10);
    let before = st
        .factory
        .as_ref()
        .unwrap()
        .window([POS.x, POS.y, POS.z])
        .unwrap();
    assert_eq!((before.rev, before.inputs.len()), (0, 0));
    send(&mut st, 1, &cmd(Kind::Insert, "copper_ore", 4, 0)).unwrap();
    let w = st
        .factory
        .as_ref()
        .unwrap()
        .window([POS.x, POS.y, POS.z])
        .unwrap();
    assert_eq!(w.rev, 1);
    assert_eq!(w.inputs, vec![("copper_ore".to_owned(), 4)]);
    // 编码经快照往返：客户端按同一份字节解出同样的窗口。
    let snap = MachineSnapshot {
        revision: w.rev,
        data: Some(w.encode()),
    };
    let back = MachineSnapshot::decode(&snap.encode().unwrap()).unwrap();
    assert_eq!(
        mw_factory_host::MachineWindow::decode(&back.data.unwrap()).unwrap(),
        w
    );
    // 没有机器的坐标没有窗口。
    assert!(st
        .factory
        .as_ref()
        .unwrap()
        .window([POS.x, POS.y, POS.z + 3])
        .is_none());
}

#[test]
fn the_machine_request_carries_the_ticket_and_the_position() {
    let ticket = [7u8; 32];
    let req = crate::authority::factory_query::request_bytes(&ticket, [1, -2, 3]);
    assert_eq!(&req[..4], b"MWF1");
    assert_eq!(crate::serve::ticket_of(&req), Some(ticket));
    assert_eq!(req.len(), 4 + 32 + 12);
    assert!(crate::session_tcp::lane_of(&req) == 0, "小请求走小通道");
}

#[test]
fn choosing_a_recipe_goes_through_the_journal_path_and_shows_in_the_window() {
    use mw_mod_factory::recipe_item;
    let mut st = state(1);
    let window = |st: &AuthorityState| {
        st.factory
            .as_ref()
            .unwrap()
            .window([POS.x, POS.y, POS.z])
            .unwrap()
    };
    let first = window(&st).recipes.first().expect("破碎机有配方").id;
    assert_eq!(window(&st).choice, None);
    let receipt = send(
        &mut st,
        1,
        &cmd(Kind::Choose, &recipe_item(Some(first)), 1, 0),
    )
    .unwrap();
    assert_eq!(receipt.revision, 1);
    assert_eq!(window(&st).choice, Some(first));
    // 不属于这台机器的配方整条拒绝，修订不变。
    assert!(send(
        &mut st,
        2,
        &cmd(Kind::Choose, &recipe_item(Some(u32::MAX)), 1, 0)
    )
    .is_err());
    assert_eq!(st.factory.as_ref().unwrap().rev(), 1);
    assert_eq!(window(&st).choice, Some(first));
    send(&mut st, 3, &cmd(Kind::Choose, &recipe_item(None), 1, 0)).unwrap();
    assert_eq!(window(&st).choice, None);
}

#[test]
fn withdrawing_gives_the_input_stock_back_and_never_more_than_is_there() {
    let mut st = state(10);
    send(&mut st, 1, &cmd(Kind::Insert, "copper_ore", 4, 0)).unwrap();
    let in_machine = ore_in_machine(st.factory.as_mut().unwrap());
    assert!(in_machine > 0);
    send(&mut st, 2, &cmd(Kind::Withdraw, "copper_ore", 100, 0)).unwrap();
    assert_eq!(ore_in_machine(st.factory.as_mut().unwrap()), 0);
    assert_eq!(in_bag(&st), 10, "一件不多一件不少");
    assert!(
        send(&mut st, 3, &cmd(Kind::Withdraw, "copper_ore", 1, 0)).is_err(),
        "没有存货了"
    );
}

/// 测试用处理者：认领机器所在格，使用一次往输入口塞一个铜矿。
fn crank_usable(_: &mw_factory_host::Industry, cell: mw_world::BlockPos) -> bool {
    cell == POS
}

fn crank_act(shop: &mut mw_factory_host::Industry, cell: mw_world::BlockPos) -> bool {
    let id = shop.items().id("copper_ore").unwrap().0;
    let moved = shop.with_machine(cell, |m| m.input.insert(id, 1));
    shop.set_notice(mw_mod_factory::REMOTE_PAIRED);
    moved.is_some_and(|n| n > 0)
}

#[test]
fn using_a_block_runs_its_handler_through_the_journal_and_unclaimed_blocks_are_refused() {
    let mut st = state(1);
    let use_cmd = || cmd(Kind::Use, mw_mod_factory::USE_ITEM, 1, 0);
    // 没有处理者认领：整条拒绝，修订不动。
    assert!(send(&mut st, 1, &use_cmd()).is_err());
    assert_eq!(st.factory.as_ref().unwrap().rev(), 0);
    st.factory
        .as_mut()
        .unwrap()
        .state_mut()
        .industry
        .register_use(mw_factory_host::UseHandler {
            usable: crank_usable,
            act: crank_act,
        });
    let receipt = send(&mut st, 2, &use_cmd()).unwrap();
    assert_eq!(receipt.revision, 1);
    // 处理者留下的提示编码随回执带给客户端。
    assert_eq!(
        receipt.placements,
        mw_mod_factory::use_notice_code(mw_mod_factory::REMOTE_PAIRED)
    );
    assert_eq!(ore_in_machine(st.factory.as_mut().unwrap()), 1);
    send(&mut st, 3, &use_cmd()).unwrap();
    assert_eq!(ore_in_machine(st.factory.as_mut().unwrap()), 2);
    // 使用不动背包。
    assert_eq!(in_bag(&st), 1);
}

mod covers;
mod dispatch;
mod frequency;
mod web_ops;
mod web_restart;
