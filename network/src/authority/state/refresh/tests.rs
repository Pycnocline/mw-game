//! 脏集与掉落物差量发布刷新测试。

use super::*;
use crate::authority::publish::build_publications;
use crate::authority::terrain::TerrainModule;
use anyhow::bail;
use mw_mod_drops::{DropView, DropsSnapshot, DROPS_ID};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, WorldConfig,
};
use mw_world::{Chunk, ChunkPos, NameTable};
use std::sync::{Arc, Mutex, RwLock};

pub(super) struct ScriptedDropsModule(pub(super) Arc<Mutex<DropsSnapshot>>);
impl Module for ScriptedDropsModule {
    fn id(&self) -> &'static str {
        DROPS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(ScriptedDropsSystem(Arc::clone(&self.0)))
    }
}

struct ScriptedDropsSystem(Arc<Mutex<DropsSnapshot>>);
impl System for ScriptedDropsSystem {
    type Snapshot = DropsSnapshot;
    fn name(&self) -> &'static str {
        DROPS_ID
    }
    fn stage(&self) -> Stage {
        Stage::Sim
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut guard = self.0.lock().unwrap();
        guard.now_ms += 50;
        for d in &mut guard.drops {
            d.age += 0.05;
        }
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> DropsSnapshot {
        self.0.lock().unwrap().clone()
    }
    fn save(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self(Arc::clone(&self.0)))
    }
}

pub(super) fn make_drop(id: u64, pos: [f32; 3], item: u32, count: u32) -> DropView {
    DropView {
        id,
        pos,
        vel: [0.0; 3],
        item,
        data: 0,
        count,
        age: 0.0,
        delay: 0.0,
    }
}

pub(super) fn build_fixture(
    positions: &BTreeSet<ChunkPos>,
    initial_drops: Vec<DropView>,
) -> (AuthorityState, Arc<Mutex<DropsSnapshot>>) {
    let blocks = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let items = Arc::new(NameTable::from_names(vec![
        "base:iron".into(),
        "base:copper".into(),
    ]));
    let chunks: BTreeMap<ChunkPos, Chunk> =
        positions.iter().map(|&p| (p, Chunk::default())).collect();
    let snap = DropsSnapshot {
        now_ms: 0,
        drop_count: initial_drops.len(),
        total_spawned: initial_drops.len() as u64,
        total_picked: 0,
        drops: initial_drops,
        locs: Default::default(),
    };
    let shared = Arc::new(Mutex::new(snap.clone()));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*blocks).clone(), chunks));
    set.add(ScriptedDropsModule(Arc::clone(&shared)));
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    let terrain = world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap().1;
    let (pubs, published_drops) = build_publications(
        positions,
        (1, 0),
        &terrain.chunks,
        Some(&snap),
        &blocks,
        &items,
        true,
    )
    .unwrap();
    let st = AuthorityState::for_test(
        world,
        blocks,
        items,
        Arc::new(RwLock::new(pubs)),
        published_drops,
    );
    (st, shared)
}

pub(super) fn place(st: &mut AuthorityState, x: i32, y: i32, z: i32, op: u64) -> ChunkPos {
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap();
    let receipt = st
        .world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: 1,
            op,
            expected_revision,
            payload: format!("place {x} {y} {z} base:stone").into_bytes(),
        })
        .unwrap();
    let pos = ChunkPos::new(
        i32::from_le_bytes(receipt.output[0..4].try_into().unwrap()),
        i32::from_le_bytes(receipt.output[4..8].try_into().unwrap()),
        i32::from_le_bytes(receipt.output[8..12].try_into().unwrap()),
    );
    st.dirty_chunks.insert(pos);
    st.publish_dirty.insert(pos);
    pos
}

#[test]
fn eight_thousand_chunks_single_edit_reencodes_one_chunk() {
    let mut positions = BTreeSet::new();
    for x in 0..20 {
        for y in 0..20 {
            for z in 0..20 {
                positions.insert(ChunkPos::new(x, y, z));
            }
        }
    }
    let (mut st, _) = build_fixture(&positions, Vec::new());
    place(&mut st, 1, 2, 3, 1);
    assert_eq!(refresh_publications(&mut st).unwrap(), 1);
    assert_eq!(st.encoded_chunks, 1);
    assert!(st.publish_dirty.is_empty());
}

#[test]
fn stationary_drops_hundred_ticks_reencode_zero_chunks() {
    let positions: BTreeSet<ChunkPos> = (0..10).map(|x| ChunkPos::new(x, 0, 0)).collect();
    let drops = (0..50u64)
        .map(|i| make_drop(i + 1, [((i % 10) * 16 + 2) as f32, 1.0, 2.0], 0, 1))
        .collect();
    let (mut st, _) = build_fixture(&positions, drops);
    let start_rev = st.next_scene_rev;
    for _ in 0..100 {
        st.world.step().unwrap();
        assert_eq!(refresh_publications(&mut st).unwrap(), 0);
    }
    assert_eq!(st.encoded_chunks, 0);
    assert_eq!(st.next_scene_rev, start_rev);
}

#[test]
fn drop_lifecycle_updates_old_and_new_chunks_and_ignores_outside() {
    let p0 = ChunkPos::new(0, 0, 0);
    let p1 = ChunkPos::new(1, 0, 0);
    let (mut st, shared) = build_fixture(&BTreeSet::from([p0, p1]), Vec::new());

    {
        let mut g = shared.lock().unwrap();
        g.drops = vec![
            make_drop(1, [2.0, 1.0, 2.0], 0, 1),
            make_drop(2, [3.0, 1.0, 2.0], 0, 2),
            make_drop(99, [999.0, 1.0, 2.0], 0, 1),
        ];
    }
    st.world.step().unwrap();
    assert_eq!(refresh_publications(&mut st).unwrap(), 1);
    assert_eq!(st.published_drops.get(&p0).map(BTreeMap::len), Some(2));
    assert!(!st.published_drops.contains_key(&ChunkPos::new(62, 0, 0)));

    shared.lock().unwrap().drops[0].pos = [4.0, 1.0, 2.0];
    st.world.step().unwrap();
    assert_eq!(refresh_publications(&mut st).unwrap(), 1);

    shared.lock().unwrap().drops[0].pos = [18.0, 1.0, 2.0];
    st.world.step().unwrap();
    assert_eq!(refresh_publications(&mut st).unwrap(), 2);
    assert_eq!(st.published_drops[&p0].len(), 1);
    assert_eq!(st.published_drops[&p1].len(), 1);

    {
        let mut g = shared.lock().unwrap();
        g.drops.retain(|d| d.id != 2);
        g.drops[0].count = 3;
    }
    st.world.step().unwrap();
    assert_eq!(refresh_publications(&mut st).unwrap(), 2);
    assert!(!st.published_drops.contains_key(&p0));
    assert_eq!(st.published_drops[&p1].len(), 1);

    shared.lock().unwrap().drops.retain(|d| d.id != 1);
    st.world.step().unwrap();
    assert_eq!(refresh_publications(&mut st).unwrap(), 1);
    assert!(st.published_drops.is_empty());
}

#[test]
fn encoding_failure_leaves_publications_and_revision_untouched() {
    let p0 = ChunkPos::new(0, 0, 0);
    let p1 = ChunkPos::new(1, 0, 0);
    let (mut st, _) = build_fixture(&BTreeSet::from([p0, p1]), Vec::new());
    let before_p0 = st.publications.read().unwrap()[&p0].reply_for_test([0; 32]);
    let before_p1 = st.publications.read().unwrap()[&p1].reply_for_test([0; 32]);
    let rev_before = st.next_scene_rev;

    place(&mut st, 1, 1, 1, 1);
    place(&mut st, 17, 1, 1, 2);
    let mut calls = 0usize;
    let err = refresh_publications_with(&mut st, |base, scene, blocks, items| {
        calls += 1;
        if calls == 2 {
            bail!("injected encoding failure");
        }
        encode_publication(base, scene, blocks, items)
    })
    .unwrap_err();
    assert!(err.to_string().contains("injected"));
    assert_eq!(st.next_scene_rev, rev_before);
    assert_eq!(st.encoded_chunks, 0);
    assert_eq!(st.publish_dirty, BTreeSet::from([p0, p1]));
    assert_eq!(
        st.publications.read().unwrap()[&p0].reply_for_test([0; 32]),
        before_p0
    );
    assert_eq!(
        st.publications.read().unwrap()[&p1].reply_for_test([0; 32]),
        before_p1
    );
}
