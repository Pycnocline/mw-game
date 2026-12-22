//! 服务端爆炸：地形、掉落、伤害、地界、开关、存档与崩溃恢复。

mod flood;
mod limits;
mod stress;

use super::blast::save::GROUPS_DOMAIN;
use super::*;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::hash_ticket;
use crate::authority::policy::BlastAccess;
use crate::authority::publish::build_publications;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::{BlockId, Chunk, NameTable};
use std::collections::BTreeMap;
use std::sync::Arc;

const AIR: BlockId = BlockId(0);
const STONE: BlockId = BlockId(1);
const CHARGE: BlockId = BlockId(2);
const CHEST: BlockId = BlockId(3);
const LEVER_ON: BlockId = BlockId(5);
const P: PlayerId = PlayerId(1);
const Q: PlayerId = PlayerId(2);
const BOMB: [i32; 3] = [8, 8, 8];

/// `side`³ 个区块的石头，`put` 覆盖其中一些格子；两名玩家都能改全部区块，只有 1 号是管理员。
fn host(side: i32, put: &[([i32; 3], BlockId)]) -> AuthorityState {
    let table = |v: &[&str]| {
        let names = v.iter().map(|n| format!("base:{n}")).collect();
        Arc::new(NameTable::from_names(names))
    };
    let names = table(&[
        "air",
        "stone",
        "charge",
        "chest",
        "charge_lit",
        "lever_on",
        "water",
    ]);
    let items = table(&["cobble", "stone"]);
    let mut chunks = BTreeMap::new();
    for i in 0..side.pow(3) {
        let at = ChunkPos::new(i % side, i / side % side, i / side / side);
        chunks.insert(at, Chunk::filled(STONE));
    }
    for &(p, id) in put {
        let at = mw_world::BlockPos::new(p[0], p[1], p[2]);
        chunks.get_mut(&at.chunk()).unwrap().set(at.local(), id);
    }
    let mut grants = AuthorityGrants::new();
    for (n, player) in [(1, P), (2, Q)] {
        for &at in chunks.keys() {
            grants.grant(hash_ticket(&[n; 32]), player, 1, at).unwrap();
        }
    }
    grants.set_admin(P, true);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    set.add(mw_mod_drops::DropsModule);
    let config = WorldConfig {
        tick_ms: 50,
        ..Default::default()
    };
    let world = set.build(config).unwrap();
    let chunks = &world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1
        .chunks;
    let all = chunks.keys().copied().collect();
    let (published, drops) =
        build_publications(&all, (1, 0), chunks, None, &names, &items, true).unwrap();
    let published = Arc::new(std::sync::RwLock::new(published));
    let mut st = AuthorityState::for_test(world, names, items, published, drops);
    st.explicit_items = true;
    st.grants = grants;
    st
}

fn run(st: &mut AuthorityState, ticks: u32) {
    for _ in 0..ticks {
        st.world.advance(50).unwrap();
        st.step_nature().unwrap();
        st.step_circuit().unwrap();
    }
}

fn terrain(st: &AuthorityState) -> &TerrainSnapshot {
    st.world.snapshot_of(TERRAIN_ID).unwrap().1
}

fn at(st: &AuthorityState, p: [i32; 3]) -> BlockId {
    let p = mw_world::BlockPos::new(p[0], p[1], p[2]);
    terrain(st).chunks[&p.chunk()].get(p.local())
}

fn holes(st: &AuthorityState, chunk: ChunkPos) -> usize {
    let cells = terrain(st).chunks[&chunk].iter();
    cells.filter(|(_, b)| *b == AIR).count()
}

fn dropped(st: &AuthorityState) -> u64 {
    let drops = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    drops.total_spawned
}

#[test]
fn a_charge_digs_a_hole_spares_devices_and_leaves_some_spoil() {
    let mut st = host(1, &[(BOMB, CHARGE), ([10, 8, 8], CHEST)]);
    assert_eq!(st.ignite_charges(P, &[BOMB, [1, 1, 1]], 200).unwrap(), 1);
    assert_eq!(st.ignite_charges(P, &[BOMB], 200).unwrap(), 0);
    run(&mut st, 3);
    assert_eq!(at(&st, BOMB), CHARGE, "引信没烧完");
    run(&mut st, 10);
    let dug = holes(&st, ChunkPos::new(0, 0, 0)) as u64;
    assert!(dug > 20, "{dug}");
    assert_eq!(at(&st, [10, 8, 8]), CHEST);
    let spoil = dropped(&st);
    assert!(spoil > 0 && spoil < dug, "{spoil} / {dug}");
    assert!(st.dirty_chunks.contains(&ChunkPos::new(0, 0, 0)));
    let rev = st.world.revision(TERRAIN_ID);
    run(&mut st, 10);
    assert_eq!(st.world.revision(TERRAIN_ID), rev, "炸完不再写入");
}

#[test]
fn the_blast_stops_where_the_lighter_may_not_build() {
    let bomb = [15, 8, 8];
    let next = ChunkPos::new(1, 0, 0);
    let mut open = host(2, &[(bomb, CHARGE)]);
    open.ignite_charges(P, &[bomb], 50).unwrap();
    run(&mut open, 10);
    assert!(holes(&open, next) > 0);
    let mut fenced = host(2, &[(bomb, CHARGE)]);
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&[1; 32]), P, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    grants.set_admin(P, true);
    fenced.grants = grants;
    fenced.ignite_charges(P, &[bomb], 50).unwrap();
    run(&mut fenced, 10);
    assert!(holes(&fenced, ChunkPos::new(0, 0, 0)) > 0);
    assert_eq!(holes(&fenced, next), 0);
    assert!(fenced.blast_idle(), "别人的地界不用等");
}

/// 引信烧着时点火人失去了这块地：不炸，也不会一直占着。
#[test]
fn a_fuse_on_land_that_is_no_longer_the_lighters_goes_out() {
    let mut st = host(1, &[(BOMB, CHARGE)]);
    st.ignite_charges(P, &[BOMB], 200).unwrap();
    st.grants = AuthorityGrants::new();
    st.grants.set_admin(P, true);
    run(&mut st, 10);
    assert_eq!(at(&st, BOMB), CHARGE);
    assert!(st.blast_idle());
}

#[test]
fn the_switch_decides_who_may_use_charges_and_puts_fuses_out() {
    let mut st = host(1, &[(BOMB, CHARGE)]);
    assert!(st.blast_denied(P).is_none());
    assert!(st.blast_denied(Q).is_some(), "默认只给管理员");
    st.grants.set_blast_access(BlastAccess::Everyone);
    assert!(st.blast_denied(Q).is_none());
    st.ignite_charges(Q, &[BOMB], 200).unwrap();
    st.grants.set_blast_access(BlastAccess::Off);
    assert!(st.blast_denied(P).is_some());
    run(&mut st, 1);
    st.grants.set_blast_access(BlastAccess::Everyone);
    run(&mut st, 20);
    assert_eq!(at(&st, BOMB), CHARGE);
    assert!(st.unlit_charge(BOMB, "base:charge_lit"), "熄了的可以重点");
}

#[test]
fn players_near_the_blast_are_hurt_and_far_ones_are_not() {
    let mut st = host(1, &[(BOMB, CHARGE)]);
    st.admit_player(P, None, [9.5, 8.0, 8.5], 0);
    let cfg = st.vitals.state.config().clone();
    st.vitals
        .state
        .insert(P.0, mw_mod_vitals::VitalsRec::fresh(&cfg), 0);
    let full = st.vitals.rec(P.0).unwrap().health();
    for (feet, hurt) in [([1.5, 1.0, 1.5], false), ([9.5, 8.0, 8.5], true)] {
        st.stand_for_test(P, feet);
        st.ignite_charges(P, &[BOMB], 50).unwrap();
        run(&mut st, 8);
        assert_eq!(st.vitals.rec(P.0).unwrap().health() < full, hurt);
        st.land_bulk(&crate::authority::terrain::bulk::group(&[(BOMB, CHARGE)]))
            .unwrap();
    }
}

#[test]
fn a_half_burnt_blast_survives_a_restart() {
    let mut st = host(1, &[(BOMB, CHARGE)]);
    st.ignite_charges(P, &[BOMB], 400).unwrap();
    run(&mut st, 3);
    let mut store = MemoryStore::default();
    st.wildlife.save(&mut store).unwrap();
    let bytes = store.read_state(GROUPS_DOMAIN).unwrap().unwrap();
    let again = Wildlife::open(&mut store, 0, 150, &BTreeSet::new(), Default::default()).unwrap();
    let mut second = MemoryStore::default();
    again.save(&mut second).unwrap();
    assert_eq!(second.read_state(GROUPS_DOMAIN).unwrap().unwrap(), bytes);
    st.wildlife = again;
    run(&mut st, 12);
    assert_eq!(at(&st, BOMB), AIR);
}

/// 崩溃后从开局重放日志：炸掉的地形、掉落件数与修订都和崩溃前一样，不多不少。
#[test]
fn a_crash_after_the_blast_replays_to_the_same_world() {
    let dir = tempfile::tempdir().unwrap();
    let put: Vec<_> = (4..12).map(|x| ([x, 8, 8], CHARGE)).collect();
    let mut st = host(1, &put);
    st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    st.ignite_charges(P, &[[4, 8, 8]], 50).unwrap();
    run(&mut st, 20);
    drop(st.handoff.take());
    let mut back = host(1, &put);
    back.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    recover(&mut back, 0).unwrap();
    assert!(dropped(&st) > 0);
    assert_eq!(dropped(&back), dropped(&st));
    let revision = |st: &AuthorityState| st.world.revision(TERRAIN_ID);
    assert_eq!(revision(&back), revision(&st));
    let cells = |st: &AuthorityState| -> Vec<BlockId> {
        let chunk = &terrain(st).chunks[&ChunkPos::new(0, 0, 0)];
        chunk.iter().map(|(_, b)| b).collect()
    };
    assert_eq!(cells(&back), cells(&st));
    assert!(back.dirty_chunks.contains(&ChunkPos::new(0, 0, 0)));
}
