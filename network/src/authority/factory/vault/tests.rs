//! 服务端库网：存档往返、终端查询、下单撤单与重放。
use super::*;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_vault::run_vault_cmd;
use crate::authority::pack_wire;
use crate::authority::players::Players;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::{Admit, Digest, OpId, Phase, PlayerId};
use mw_vault_host::{disk_stack, written_card, Carried, DraftNames, GearOp, PatternDraft, RackUse};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, World};
use std::sync::Arc;
const ME: PlayerId = PlayerId(7);
const TERM: [i32; 3] = [3, 1, 1];
const BOX: [i32; 3] = [2, 1, 3]; // 外接口旁的空箱子。
fn plan() -> PackPlan {
    let ids = "machine logistics structure power vault blocks";
    let ordered = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| ids.split(' ').any(|i| i == m.id))
        .collect();
    PackPlan { ordered }
}
#[test]
fn racks_survive_a_server_reopen() {
    let plan = plan();
    let packs = mw_packs::builtin();
    let mut reg = Registry::new();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
    }
    let (items, _) = pack_wire::build(&plan).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    // 单机写下的盘架：一个盘架里插一张盘。
    let pos = BlockPos::new(1, 1, 1);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(mw_world::AIR));
    world.set_block(pos, reg.lookup("base:vault_rack").unwrap());
    let mut before = VaultNet::new(&reg);
    let events = world.drain_events();
    before.apply(&world, &events, &events);
    let disk = mw_vault_host::disk_for("vault_disk_1").unwrap();
    let stack = disk_stack(&items, &disk).unwrap();
    assert_eq!(before.use_rack(pos, Some(stack), &items), RackUse::Inserted);
    assert!(before.save_state(&mut store, &items).is_empty());
    let mut host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
        .unwrap()
        .expect("factory");
    assert!(host.vault.is_some());
    let term = BlockPos::new(3, 1, 1);
    let line = BlockPos::new(2, 1, 1);
    let mut chunk = Chunk::filled(mw_world::AIR);
    chunk.set(pos.local(), reg.lookup("base:vault_rack").unwrap());
    chunk.set(line.local(), reg.lookup("base:vault_line_light").unwrap());
    chunk.set(term.local(), reg.lookup("base:vault_term").unwrap());
    let snap = crate::authority::terrain::TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: [(ChunkPos::new(0, 0, 0), chunk)].into(),
    };
    host.step(&snap, &[([0, 0, 0], 1)].into(), 0).unwrap();
    let view = host.vault_view([3, 1, 1], None).expect("terminal online");
    assert!(view.lines.is_empty() && view.orders.is_empty());
    assert_eq!(TerminalView::decode(&view.encode()), Ok(view));
    let rack = host.vault_view([1, 1, 1], None).expect("rack window");
    assert!(matches!(rack.page, Some(RemotePage::Drive(_))) && rack.lines.is_empty());
    assert_eq!(TerminalView::decode(&rack.encode()), Ok(rack));
    host.save(&mut store).unwrap();
    let mut after = VaultNet::new(&reg);
    assert!(after.load_state(&mut store, &items).is_empty());
    after.apply(&world, &events, &events);
    assert_eq!(after.use_rack(pos, None, &items), RackUse::Ejected(stack));
}
/// 一个有库网的服务端：终端、盘架（里面有 8 块木板）和放着“木棍”卡的装配台。
fn server() -> (tempfile::TempDir, AuthorityState) {
    let plan = plan();
    let packs = mw_packs::builtin();
    let mut reg = Registry::new();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
    }
    let (items, recipes) = pack_wire::build(&plan).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let blocks = [
        ([1, 1, 1], "base:vault_rack"),
        ([2, 1, 1], "base:vault_line_light"),
        (TERM, "base:vault_term"),
        ([2, 2, 1], "base:vault_assembler"),
        ([3, 2, 1], "base:rack_cabinet"),
        ([2, 1, 2], "base:vault_port_ext"),
        (BOX, "base:chest"),
    ];
    let at = |p: [i32; 3]| BlockPos::new(p[0], p[1], p[2]);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(mw_world::AIR));
    let mut chunk = Chunk::filled(mw_world::AIR);
    for (p, name) in blocks {
        let id = reg.lookup(name).unwrap();
        world.set_block(at(p), id);
        chunk.set(at(p).local(), id);
    }
    let mut single = VaultNet::new(&reg);
    let events = world.drain_events();
    single.apply(&world, &events, &events);
    let plank = items.id("plank").unwrap();
    let mut disk = mw_vault_host::disk_for("vault_disk_1").unwrap();
    disk.insert(plank.0, 8);
    let stack = disk_stack(&items, &disk).unwrap();
    single.use_rack(at([1, 1, 1]), Some(stack), &items);
    let mut inputs = [None; 9];
    inputs[0] = Some((plank.0, 1));
    inputs[3] = Some((plank.0, 1));
    let draft = PatternDraft {
        inputs,
        ..Default::default()
    };
    let card = written_card(&items, &recipes, &draft).expect("木棍配方");
    assert!(single.card_insert(at([2, 2, 1]), 0, card, &items, &world, &reg));
    assert!(single.save_state(&mut store, &items).is_empty());
    let names = Arc::new(NameTable::from_names(
        (0..reg.len() as u32)
            .map(|i| reg.def(mw_world::BlockId(i)).unwrap().name.clone())
            .collect(),
    ));
    let mut set = ModuleSet::new();
    set.add(crate::authority::terrain::TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let published = crew::resident(&world, &names);
    let mut st = AuthorityState::for_test(
        world,
        names,
        Arc::new(NameTable::from_names(vec!["base:plank".to_owned()])),
        published,
        Default::default(),
    );
    st.factory = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store).unwrap();
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    st.players.admit(ME, None, [3.5, 1.0, 3.5], 0);
    st.sync_factory().unwrap();
    (dir, st)
}
fn send(st: &mut AuthorityState, n: u64, op: VaultOp) -> anyhow::Result<CommandReceipt> {
    send_at(st, n, TERM, op)
}

fn send_at(
    st: &mut AuthorityState,
    n: u64,
    pos: [i32; 3],
    op: VaultOp,
) -> anyhow::Result<CommandReceipt> {
    if matches!(st.sessions.phase(ME), Phase::Suspended { .. }) {
        st.sessions.resume(ME, 1, 0, 0, 0).unwrap();
    } else {
        st.sessions.secure_verified(ME);
        st.sessions.authenticated(ME, 1).unwrap();
    }
    assert!(matches!(
        st.sessions.submit(ME, OpId(n), Digest(n)),
        Ok(Admit::New)
    ));
    let cmd = AuthorityCommand::Vault { pos, op };
    let bytes = cmd.encode().unwrap();
    assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);
    run_vault_cmd(st, &[0; 32], (ME, OpId(n), Digest(n)), &cmd, 0)
}

fn planks(st: &mut AuthorityState) -> u64 {
    let view = st.factory.as_mut().unwrap().vault_view(TERM, None).unwrap();
    let line = view.lines.iter().find(|l| l.key == "plank");
    line.map_or(0, |l| l.count)
}

fn sticks(qty: u64) -> VaultOp {
    VaultOp::OrderStart {
        item: "stick".into(),
        qty,
    }
}

#[test]
fn ordering_and_cancelling_over_the_wire_moves_goods_once() {
    let (_dir, mut st) = server();
    assert!(send(&mut st, 1, sticks(1000)).is_err(), "缺料不能开工");
    assert_eq!(planks(&mut st), 8);
    assert_eq!(st.factory.as_ref().unwrap().vault_rev(), 0);
    assert_eq!(send(&mut st, 2, sticks(4)).unwrap().revision, 1);
    let view = st.factory.as_mut().unwrap().vault_view(TERM, None).unwrap();
    assert_eq!(view.orders.len(), 1);
    assert_eq!(view.orders[0].item, "stick");
    assert!(planks(&mut st) < 8, "开工时扣料");
    let id = view.orders[0].id;
    assert!(send(&mut st, 3, VaultOp::OrderCancel { id: id + 1 }).is_err());
    send(&mut st, 4, VaultOp::OrderCancel { id }).unwrap();
}

#[test]
fn replaying_a_logged_order_runs_it_once_and_aligns_the_revision() {
    let (_dir, mut st) = server();
    let part = st.vault_part(TERM, &sticks(4)).unwrap();
    assert_eq!((part.pre, part.post), (0, 1));
    assert_eq!(current_rev(&mut st, &part.name).unwrap(), 0);
    redo(&mut st, &part.name, &part.stage, part.post).unwrap();
    assert_eq!(current_rev(&mut st, &part.name).unwrap(), 1);
    let view = st.factory.as_mut().unwrap().vault_view(TERM, None).unwrap();
    assert_eq!(view.orders.len(), 1);
    // 做不成的记录只对齐修订，不拒绝开服。
    let bad = st.vault_part(TERM, &sticks(1000)).unwrap();
    redo(&mut st, &bad.name, &bad.stage, bad.post).unwrap();
    assert_eq!(current_rev(&mut st, &bad.name).unwrap(), 2);
}

fn bag(st: &AuthorityState, item: &str) -> u32 {
    let id = st.players.registry().id(item).unwrap();
    let core = st.players.core(ME).unwrap();
    core.inv(mw_mod_player::Mode::Survival).inv.count(id)
}

#[test]
fn taking_and_storing_over_the_wire_moves_goods_between_bag_and_network() {
    let (_dir, mut st) = server();
    let take = |qty| VaultOp::Take {
        item: "plank".into(),
        qty,
    };
    assert!(send(&mut st, 1, take(9)).is_err(), "网络里只有 8 个");
    assert_eq!(planks(&mut st), 8);
    send(&mut st, 2, take(5)).unwrap();
    assert_eq!((planks(&mut st), bag(&st, "plank")), (3, 5));
    let put = |item: &str, qty| VaultOp::Put {
        slot: 0,
        item: item.into(),
        qty,
    };
    assert!(
        send(&mut st, 3, put("stick", 1)).is_err(),
        "格里不是这种物品"
    );
    assert!(
        send(&mut st, 4, put("plank", 6)).is_err(),
        "背包里只有 5 个"
    );
    assert_eq!(planks(&mut st), 3);
    send(&mut st, 5, put("plank", 2)).unwrap();
    assert_eq!((planks(&mut st), bag(&st, "plank")), (5, 3));
    assert_eq!(st.factory.as_ref().unwrap().vault_rev(), 2);
}

#[test]
fn ordering_something_already_in_stock_still_makes_new_ones() {
    let (_dir, mut st) = server();
    let stage = st.players.plan_give(ME, "stick", 16).unwrap();
    st.players.commit_stage(stage, 0);
    let put = VaultOp::Put {
        slot: 0,
        item: "stick".into(),
        qty: 16,
    };
    send(&mut st, 1, put).unwrap();
    send(&mut st, 2, sticks(4)).unwrap();
    assert!(planks(&mut st) < 8, "库里有木棍也要扣料现做");
}

#[test]
fn a_query_can_ask_for_a_plan_without_taking_stock() {
    let (_dir, mut st) = server();
    let ask = PlanAsk {
        item: "stick".into(),
        qty: 4,
    };
    let factory = st.factory.as_mut().unwrap();
    let view = factory.vault_view(TERM, Some(ask.clone())).unwrap();
    let plan = view.plan.expect("有计划");
    assert!(plan.ready && plan.ask == ask);
    assert!(plan.rows.iter().any(|r| r.item == "plank" && r.used > 0));
    assert!(view.orders.is_empty());
    let back = TerminalView::decode(&factory.vault_view(TERM, Some(ask)).unwrap().encode());
    assert!(back.unwrap().plan.is_some());
}
mod bulk_void;
mod crew;
mod cursor;
mod external;
mod fluid;
mod gear;
mod signal;
mod web;
