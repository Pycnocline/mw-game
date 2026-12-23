//! 服务端树叶原木支撑、分批枯萎、存档往返与经 `writers::LEAVES` 掉落树苗测试。

use super::super::physics::PHYSICS_DOMAIN;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_runtime::{MemoryStore, ModuleSet, StateStore, WorldConfig};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable, AIR};
use std::sync::Arc;

const P0: ChunkPos = ChunkPos::new(0, 0, 0);

fn run(st: &mut AuthorityState, step_ms: u64, total_ms: u64) {
    for _ in 0..total_ms / step_ms {
        st.world.advance(step_ms).unwrap();
        st.step_physics().unwrap();
    }
}

fn at_in(st: &AuthorityState, chunk: ChunkPos, x: u8, y: u8, z: u8) -> BlockId {
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1;
    snap.chunks[&chunk].get(LocalPos::new(x, y, z))
}

#[test]
fn chopped_log_decays_leaves_gradually_and_persists_across_save() {
    let mut v: Vec<String> = ["air", "stone", "sand", "water", "log", "leaves"]
        .map(|n| format!("base:{n}"))
        .into();
    v.extend((1..8).map(|i| format!("base:water_flow{i}")));
    let names = Arc::new(NameTable::from_names(v));
    let (log, leaves) = (BlockId(4), BlockId(5));
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(5, 5, 5), log);
    let mut crown = Vec::new();
    for dy in -1..=1i32 {
        for dx in -1..=1i32 {
            for dz in -1..=1i32 {
                if dx == 0 && dy == 0 && dz == 0 {
                    continue;
                }
                let p = [(5 + dx) as u8, (5 + dy) as u8, (5 + dz) as u8];
                chunk.set(LocalPos::new(p[0], p[1], p[2]), leaves);
                crown.push(p);
            }
        }
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), [(P0, chunk)].into()));
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    // 完整树冠保持稳定。
    run(&mut st, 60, 1200);
    assert!(crown
        .iter()
        .all(|&p| at_in(&st, P0, p[0], p[1], p[2]) == leaves));
    // 砍下原木后分多批枯萎，存档往返不丢失待枯萎队列。
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: rev + 1,
            expected_revision: rev,
            payload: b"place 5 5 5 base:air".to_vec(),
        })
        .unwrap();
    st.mark_chunk_dirty(P0);
    run(&mut st, 60, 120);
    let mut store = MemoryStore::default();
    st.wildlife.save(&mut store).unwrap();
    let bytes = store.read_state(PHYSICS_DOMAIN).unwrap().unwrap();
    assert!(mw_mod_physics::decode_v1(&bytes).unwrap().pending_leaves() > 0);
    let mut saw_partial = false;
    for _ in 0..80 {
        run(&mut st, 60, 60);
        let left = crown
            .iter()
            .filter(|&&p| at_in(&st, P0, p[0], p[1], p[2]) == leaves)
            .count();
        if left > 0 && left < crown.len() {
            saw_partial = true;
        }
    }
    assert!(saw_partial, "服务端应分批枯萎树叶");
    assert!(crown
        .iter()
        .all(|&p| at_in(&st, P0, p[0], p[1], p[2]) == AIR));
}

#[test]
fn decayed_leaves_spawn_sapling_at_hit_coord_after_player_zero_cmd() {
    let bnames = Arc::new(NameTable::from_names(
        ["air", "stone", "log", "leaves"]
            .map(|n| format!("base:{n}"))
            .into(),
    ));
    let inames = Arc::new(NameTable::from_names(
        ["fiber", "sapling_oak", "seed_wheat"]
            .map(|n| format!("base:{n}"))
            .into(),
    ));
    let (log, leaves) = (BlockId(2), BlockId(3));
    let (cm1, c0, c1) = (
        ChunkPos::new(-1, 4, 0),
        ChunkPos::new(0, 4, 0),
        ChunkPos::new(1, 4, 0),
    );
    let (mut ch0, mut ch1) = (Chunk::default(), Chunk::default());
    // [0,70,3] 未命中对照，[16,70,3] 命中 sapling_oak；各自配一根原木支撑。
    ch0.set(LocalPos::new(0, 6, 3), leaves);
    ch0.set(LocalPos::new(1, 6, 3), log);
    ch1.set(LocalPos::new(0, 6, 3), leaves);
    ch1.set(LocalPos::new(1, 6, 3), log);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*bnames).clone(),
        [(cm1, Chunk::default()), (c0, ch0), (c1, ch1)].into(),
    ));
    set.add(mw_mod_drops::DropsModule);
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            ..Default::default()
        })
        .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        bnames,
        inames,
        Default::default(),
        Default::default(),
    );
    let mut cat = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    cat.append(
        r#"{"items":[
            {"key":"sapling_oak","name":"橡树苗","category":"material","max_stack":64,"color":1},
            {"key":"seed_wheat","name":"麦种","category":"material","max_stack":64,"color":1}
        ]}"#,
        r#"{"recipes":[]}"#,
    )
    .unwrap();
    let (items, recipes) = cat.build().unwrap();
    st.players = crate::authority::players::Players::new(Arc::new(items), Arc::new(recipes));
    st.explicit_items = true;
    // 先让物理宿主观察到完整树木并建立 seen 基线，随后以 player: 0 模拟 setblock 砍掉原木。
    run(&mut st, 60, 120);
    assert_eq!(at_in(&st, c0, 0, 6, 3), leaves);
    assert_eq!(at_in(&st, c1, 0, 6, 3), leaves);
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: 100,
            expected_revision: rev,
            payload: b"place 1 70 3 base:air".to_vec(),
        })
        .unwrap();
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: 101,
            expected_revision: rev,
            payload: b"place 17 70 3 base:air".to_vec(),
        })
        .unwrap();
    st.mark_chunk_dirty(c0);
    st.mark_chunk_dirty(c1);
    let mut spawn_pos = None;
    for _ in 0..80 {
        run(&mut st, 60, 60);
        if spawn_pos.is_none() {
            let (_, snap) = st
                .world
                .snapshot_of::<mw_mod_drops::DropsSnapshot>(mw_mod_drops::DROPS_ID)
                .unwrap();
            if let Some(d) = snap.drops.first() {
                spawn_pos = Some(d.pos);
            }
        }
    }
    assert_eq!(at_in(&st, c0, 0, 6, 3), AIR);
    assert_eq!(at_in(&st, c1, 0, 6, 3), AIR);
    let (_, drops) = st
        .world
        .snapshot_of::<mw_mod_drops::DropsSnapshot>(mw_mod_drops::DROPS_ID)
        .unwrap();
    assert_eq!(
        drops.drops.len(),
        1,
        "仅命中坐标掉 1 株树苗: {:?}",
        drops.drops
    );
    let d = &drops.drops[0];
    assert_eq!((d.item, d.count), (1, 1), "sapling_oak 序号为 1");
    let pos = spawn_pos.unwrap();
    assert!((pos[0] - 16.5).abs() < 0.5, "应落在 [16,70,3]: {pos:?}");
    assert!((pos[2] - 3.5).abs() < 0.5, "应落在 [16,70,3]: {pos:?}");
}
