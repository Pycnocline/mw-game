//! 物理经域包推进：沙落水流的拟议格子经地形命令落地，区块修订、脏集与存档同步更新。
use super::physics::PHYSICS_DOMAIN;
use super::*;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_world::{BlockId, Chunk, LocalPos, NameTable};
use std::sync::Arc;

mod leaves;

const AIR: BlockId = BlockId(0);
const STONE: BlockId = BlockId(1);
const SAND: BlockId = BlockId(2);
const WATER: BlockId = BlockId(3);
const P0: ChunkPos = ChunkPos::new(0, 0, 0);

fn names() -> Arc<NameTable> {
    let mut v: Vec<String> = ["air", "stone", "sand", "water"]
        .map(|n| format!("base:{n}"))
        .into();
    v.extend((1..8).map(|i| format!("base:water_flow{i}")));
    Arc::new(NameTable::from_names(v))
}

/// 石板地面（`y = 0`）上放一个方块 `top` 在 `(3, y, 3)`。
fn host(top: BlockId, y: u8) -> AuthorityState {
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), STONE);
        }
    }
    chunk.set(LocalPos::new(3, y, 3), top);
    let names = names();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), [(P0, chunk)].into()));
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    )
}

fn run(st: &mut AuthorityState, step_ms: u64, total_ms: u64) {
    for _ in 0..total_ms / step_ms {
        st.world.advance(step_ms).unwrap();
        st.step_physics().unwrap();
    }
}

fn cells(st: &AuthorityState) -> Vec<BlockId> {
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1;
    snap.chunks[&P0].iter().map(|(_, b)| b).collect()
}

fn at(st: &AuthorityState, x: u8, y: u8, z: u8) -> BlockId {
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1;
    snap.chunks[&P0].get(LocalPos::new(x, y, z))
}

#[test]
fn floating_sand_falls_into_terrain_and_marks_the_chunk() {
    let mut st = host(SAND, 6);
    assert!(st.dirty_chunks.is_empty());
    run(&mut st, 60, 1200);
    assert_eq!(at(&st, 3, 6, 3), AIR);
    assert_eq!(at(&st, 3, 1, 3), SAND);
    assert!(st.dirty_chunks.contains(&P0));
    assert!(st.chunk_revs[&[0, 0, 0]] >= 1, "落地写入给区块修订加一");
    // 落稳后不再有写入：修订不再变化。
    let rev = st.chunk_revs[&[0, 0, 0]];
    run(&mut st, 60, 600);
    assert_eq!(st.chunk_revs[&[0, 0, 0]], rev);
}

#[test]
fn water_spreads_through_the_terrain_write_path() {
    let mut st = host(WATER, 1);
    run(&mut st, 50, 1000);
    assert_eq!(at(&st, 3, 1, 3), WATER);
    assert_ne!(at(&st, 4, 1, 3), AIR, "水向邻格流开");
    assert!(st.chunk_revs[&[0, 0, 0]] > 0);
}

#[test]
fn different_step_sizes_reach_the_same_terrain() {
    let mut a = host(WATER, 4);
    let mut b = host(WATER, 4);
    run(&mut a, 50, 2000);
    run(&mut b, 100, 2000);
    assert_eq!(cells(&a), cells(&b));
    let mut c = host(SAND, 9);
    let mut d = host(SAND, 9);
    run(&mut c, 60, 1200);
    run(&mut d, 20, 1200);
    assert_eq!(cells(&c), cells(&d));
}

#[test]
fn edits_by_other_writers_wake_queued_blocks() {
    let mut st = host(SAND, 1);
    // 沙落稳后，管理命令在其下方开洞：该区块的修订变了，物理要重新排队。
    run(&mut st, 60, 300);
    assert_eq!(at(&st, 3, 1, 3), SAND);
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: rev + 1,
            expected_revision: rev,
            payload: b"place 3 0 3 base:air".to_vec(),
        })
        .unwrap();
    st.mark_chunk_dirty(P0);
    run(&mut st, 60, 600);
    assert_eq!(at(&st, 3, 1, 3), AIR);
    assert_eq!(at(&st, 3, 0, 3), SAND);
}

#[test]
fn physics_state_round_trips_through_the_save_domain() {
    let mut st = host(WATER, 1);
    run(&mut st, 50, 150);
    let mut store = MemoryStore::default();
    st.wildlife.save(&mut store).unwrap();
    let bytes = store.read_state(PHYSICS_DOMAIN).unwrap().unwrap();
    assert_eq!(
        bytes,
        mw_mod_physics::encode_v1(&mw_mod_physics::decode_v1(&bytes).unwrap())
    );
    let reopened =
        Wildlife::open(&mut store, 0, 150, &BTreeSet::new(), Default::default()).unwrap();
    let mut again = MemoryStore::default();
    reopened.save(&mut again).unwrap();
    assert_eq!(again.read_state(PHYSICS_DOMAIN).unwrap().unwrap(), bytes);
}
