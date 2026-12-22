//! 工程单位从库网取料：箱子不够才动网络，取料与地形同一条日志，崩溃后不多不少。

use super::*;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::hash_ticket;
use crate::authority::publish::build_publications;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use mw_construct::BuildPlan;
use mw_mod_containers::{supply_stage, supply_stock, Chest};
use std::sync::RwLock;

type Resident = Arc<RwLock<BTreeMap<ChunkPos, Arc<crate::sync::Publication>>>>;

const DEPOT: [i32; 3] = [6, 1, 1];

/// 原点区块已经驻留时的发布表，重放日志要用。
pub(super) fn resident(world: &mw_runtime::World, names: &Arc<NameTable>) -> Resident {
    let terrain = world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap().1;
    let items = Arc::new(NameTable::from_names(vec!["base:plank".to_owned()]));
    let all = [ChunkPos::new(0, 0, 0)].into();
    let made = build_publications(&all, (1, 0), &terrain.chunks, None, names, &items, true);
    Arc::new(RwLock::new(made.unwrap().0))
}

/// 库网旁放一个工程仓，仓里有 `own` 块木板。
fn site(own: u32) -> (tempfile::TempDir, AuthorityState) {
    let (dir, mut st) = server();
    let at = ChunkPos::new(0, 0, 0);
    st.grants.grant(hash_ticket(&[7; 32]), ME, 1, at).unwrap();
    st.wildlife.load(at);
    let depot = st.block_table.id(mw_crew::DEPOT_BLOCK).unwrap();
    st.land_bulk(&group(&[(DEPOT, depot)])).unwrap();
    let items = Arc::new(pack_wire::build(&plan()).unwrap().0);
    st.chests = crate::authority::chests::ChestHost::new(items);
    let empty = Chest::from_slots(vec![None; 27], st.chests.items().clone());
    st.chests.containers.insert(DEPOT, empty);
    if own > 0 {
        let add = [("plank".to_owned(), own)];
        let stage = supply_stage(&st.chests.containers, DEPOT, &add, None).unwrap();
        st.chests.commit(stage, 0);
    }
    (dir, st)
}

fn wall(st: &AuthorityState, n: i32) -> BuildPlan {
    let plank = st.block_table.id("base:planks").unwrap();
    BuildPlan::new((0..n).map(|x| (BlockPos::new(2 + x, 1, 9), plank)))
}

fn run(st: &mut AuthorityState, ticks: u32) {
    for _ in 0..ticks {
        st.world.advance(50).unwrap();
        st.wildlife.tick(50).unwrap();
        st.step_nature().unwrap();
    }
}

fn left(st: &mut AuthorityState) -> (u32, u64, usize) {
    let own = supply_stock(&st.chests.containers, &[DEPOT]);
    let plank = st.block_table.id("base:planks");
    let built = (0..12).filter(|x| st.block_at([2 + x, 1, 9]) == plank);
    let built = built.count();
    (own.get("plank").copied().unwrap_or(0), planks(st), built)
}

#[test]
fn builders_use_the_depot_first_and_then_the_network() {
    let (_dir, mut st) = site(3);
    let plan = wall(&st, 9);
    st.crew_build(ME, DEPOT, plan).unwrap();
    run(&mut st, 100);
    assert_eq!(left(&mut st), (0, 2, 9), "仓里 3 块用完，再从网络拿 6 块");
}

#[test]
fn a_short_network_gives_what_it_has_then_waits() {
    let (_dir, mut st) = site(0);
    let plan = wall(&st, 12);
    st.crew_build(ME, DEPOT, plan).unwrap();
    run(&mut st, 200);
    assert_eq!(left(&mut st), (0, 0, 8));
}

#[test]
fn a_locked_terminal_is_not_touched() {
    let (_dir, mut st) = site(3);
    let mut owned = mw_mod_containers::Access::placed(99);
    assert!(owned.install(99, true));
    let locks = &mut st.chests.containers.locks;
    locks.set(TERM, Some(Arc::new(owned)));
    let plan = wall(&st, 9);
    st.crew_build(ME, DEPOT, plan).unwrap();
    run(&mut st, 200);
    assert_eq!(left(&mut st), (0, 8, 3));
}

#[test]
fn a_crash_after_building_replays_the_draw_once() {
    let logs = tempfile::tempdir().unwrap();
    let (_dir, mut st) = site(3);
    st.handoff = Some(HandoffLog::open(logs.path()).unwrap());
    let plan = wall(&st, 9);
    st.crew_build(ME, DEPOT, plan).unwrap();
    run(&mut st, 100);
    let kept = left(&mut st);
    assert_eq!(kept, (0, 2, 9));
    drop(st.handoff.take());
    let (_dir, mut back) = site(3);
    back.handoff = Some(HandoffLog::open(logs.path()).unwrap());
    recover(&mut back, 0).unwrap();
    assert_eq!(left(&mut back), kept);
}

/// 玩家不能自己发成批取料，那样货会凭空消失。
#[test]
fn players_cannot_send_a_draw() {
    let (_dir, mut st) = server();
    let items = vec![("plank".to_owned(), 2)];
    assert!(send(&mut st, 1, VaultOp::Draw { items }).is_err());
    assert_eq!(planks(&mut st), 8);
}

#[test]
fn a_draw_is_all_or_nothing() {
    let (_dir, mut st) = server();
    let host = st.factory.as_mut().unwrap();
    let items = |a, b| VaultOp::Draw {
        items: vec![("plank".to_owned(), a), ("stick".to_owned(), b)],
    };
    assert!(!host.vault_apply(TERM, &items(2, 1)), "没有木棍");
    assert_eq!(host.vault_stock(TERM).unwrap()["plank"], 8);
    let none = VaultOp::Draw { items: Vec::new() };
    assert!(VaultOp::decode(&none.encode()).is_err());
}
