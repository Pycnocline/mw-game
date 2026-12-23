//! #2487 普通世界与运动空间存档往返、旧档脱困与严格拒读验收。
use glam::Vec3;
use mw_motion::{Quat, Seat};
use mw_physics::{MaterialDef, MaterialId, PhysicsRegistryBuilder};
use mw_play::{PackConfig, RingPlan, VoxelGame};
use mw_player::FrameInput;
use mw_save::{ChunkStore, DirStore};
use mw_space_store::{SpaceKey, Spaces};
use mw_space_walk::{encode_ring_state, Ring, RingSaveState, SavedRingPlayer, RING_NOTE_VERSION};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const DT: f32 = 1.0 / 60.0;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-2487-{label}-{}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn open_empty(dir: &Path) -> VoxelGame {
    VoxelGame::open_with_packs_and_budget(
        &Default::default(),
        Some(dir.to_path_buf()),
        2026,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
        mw_runtime::ThreadBudget::auto(2),
    )
    .unwrap()
}

fn open_default(dir: &Path) -> VoxelGame {
    VoxelGame::open(Some(dir.to_path_buf()), 2026, cfg()).unwrap()
}

#[test]
fn empty_pack_overworld_preserves_free_fall_velocity() {
    let dir_a = temp_dir("ow-cont");
    let dir_b = temp_dir("ow-split");
    let idle = FrameInput::default();

    let mut g_cont = open_empty(&dir_a);
    let mut g_split = open_empty(&dir_b);
    let start = Vec3::new(0.5, 220.0, 0.5);
    g_cont.player_mut().teleport(start);
    g_split.player_mut().teleport(start);
    wait_loaded(&mut g_cont, BlockPos::new(0, 220, 0));
    wait_loaded(&mut g_split, BlockPos::new(0, 220, 0));
    g_cont.player_mut().teleport(start);
    g_split.player_mut().teleport(start);
    g_cont.player_mut().body.vel = Vec3::new(4.2, -1.5, -2.1);
    g_split.player_mut().body.vel = Vec3::new(4.2, -1.5, -2.1);

    for _ in 0..10 {
        g_cont.frame(&idle, DT);
        g_split.frame(&idle, DT);
    }
    let (pos_save, vel_save) = (g_split.player().body.pos, g_split.player().body.vel);
    assert!(vel_save.y < -1.5, "玩家应正在加速下落：{vel_save}");
    g_split.save().unwrap();
    drop(g_split);

    let mut g_back = open_empty(&dir_b);
    assert!(g_back.player().body.pos.distance(pos_save) < 1e-4);
    assert!(g_back.player().body.vel.distance(vel_save) < 1e-4);
    wait_loaded(&mut g_back, BlockPos::new(0, 220, 0));
    for _ in 0..10 {
        g_cont.frame(&idle, DT);
        g_back.frame(&idle, DT);
    }
    assert!(
        g_back.player().body.pos.distance(g_cont.player().body.pos) < 0.05,
        "pos mismatch: back={} cont={}",
        g_back.player().body.pos,
        g_cont.player().body.pos
    );
    assert!(
        g_back.player().body.vel.distance(g_cont.player().body.vel) < 0.05,
        "vel mismatch: back={} cont={}",
        g_back.player().body.vel,
        g_cont.player().body.vel
    );

    let v0 = g_back.player().body.vel;
    for _ in 0..3 {
        g_back.save().unwrap();
        drop(g_back);
        g_back = open_empty(&dir_b);
        assert!(g_back.player().body.vel.distance(v0) < 1e-5);
    }
    let _ = (
        std::fs::remove_dir_all(&dir_a),
        std::fs::remove_dir_all(&dir_b),
    );
}

#[test]
fn material_order_change_and_pack_disable_restore_by_stable_name() {
    let mat_a = MaterialId("sample:slick".into());
    let mat_b = MaterialId("sample:grip".into());
    let def_a = MaterialDef {
        static_friction: 0.08,
        kinetic_friction: 0.04,
        restitution: 0.0,
    };
    let def_b = MaterialDef {
        static_friction: 0.95,
        kinetic_friction: 0.85,
        restitution: 0.0,
    };
    let mut b1 = PhysicsRegistryBuilder::with_defaults();
    b1.register_material(mat_a.clone(), def_a, "sample_pack")
        .unwrap();
    b1.register_material(mat_b.clone(), def_b, "sample_pack")
        .unwrap();
    let r1 = b1.freeze().unwrap();

    let mut b2 = PhysicsRegistryBuilder::with_defaults();
    b2.register_material(mat_b.clone(), def_b, "sample_pack")
        .unwrap();
    b2.register_material(mat_a.clone(), def_a, "sample_pack")
        .unwrap();
    let r2 = b2.freeze().unwrap();
    assert_eq!(r1.material(&mat_a), r2.material(&mat_a));
    assert_eq!(r1.material(&mat_b), r2.material(&mat_b));

    let base_only = PhysicsRegistryBuilder::with_defaults().freeze().unwrap();
    assert!(base_only.material(&mat_a).is_none());
    assert_eq!(
        base_only.material_or_default(&mat_a),
        base_only
            .material(&MaterialId("base:plain".into()))
            .unwrap()
    );
}

#[test]
fn ring_preserves_nonzero_velocity_extensions_and_recovers_legacy_outer_deck() {
    let dir = temp_dir("ring-motion");
    let mut game = open_default(&dir);
    let (dirt, rock) = (
        game.registry().lookup("base:dirt").unwrap(),
        game.registry().lookup("base:stone").unwrap(),
    );
    let key = game
        .spawn_ring(&RingPlan {
            center: [0.5, 400.0, 0.5],
            heading: 0.0,
            lap_seconds: 15.0,
            skin: [dirt, dirt, rock],
        })
        .unwrap();
    game.save().unwrap();
    let reg = game.registry_arc();
    drop(game);

    let ring = Ring {
        seat: Seat {
            at: [0.5, 400.0, 0.5],
            turn: Quat::IDENTITY,
        },
        drive: Ring::drive_between_periods(0, 15.0, 10.0, 4000),
    };
    let carried = mw_player::Carried {
        pos: Vec3::new(3.0, 0.0, 10.5),
        previous: Vec3::new(2.9, 0.0, 10.5),
        vel: Vec3::new(3.25, 0.5, -0.75),
        look: mw_player::Look {
            yaw: 0.5,
            pitch: -0.1,
        },
    };
    let mut note = encode_ring_state(&RingSaveState {
        version: RING_NOTE_VERSION,
        ring,
        time_ms: Some(1000),
        dim: Some(mw_worldgen::dimension::DimensionId::main().as_str().into()),
        player: Some(SavedRingPlayer {
            carried,
            on_ground: true,
            crouching: false,
            frame: "ring".into(),
            material: Some("base:stone".into()),
            constraint: None,
            external_gravity: [0.0; 3],
            substep_accum: 0.003,
        }),
        extensions: vec![
            "ext:custom_domain keep=42".into(),
            "ring_gravity vacuum".into(),
        ],
        migrated_from_legacy: false,
        unrecovered_fields: Vec::new(),
    });
    note.extend(mw_forge_ring::encode_owner(mw_forge_ring::Owner::new(
        BlockPos::new(1, 2, 3),
    )));
    rewrite_note(&dir, &reg, key, note);

    let mut reopened = open_default(&dir);
    let (on_key, inner) = reopened.on_space_motion().unwrap();
    assert_eq!(on_key, key);
    assert_eq!(inner.vel, carried.vel);
    assert!(
        !reopened.is_ring_vacuum(key),
        "熔星炉归属环读档必须忽略真空标记"
    );
    assert!(reopened.set_ring_vacuum(key, true).is_err());
    reopened.save().unwrap();
    drop(reopened);

    let mut store = DirStore::open_readonly(&dir, reg.as_ref()).unwrap();
    let (spaces, _, _) = Spaces::load(&mut store, reg.as_ref()).unwrap();
    let text = String::from_utf8(spaces.get(key).unwrap().note().to_vec()).unwrap();
    assert!(text.contains("ext:custom_domain keep=42"));
    assert!(text.contains("forge 1 2 3 whole"));
    drop(store);

    rewrite_note(
        &dir,
        &reg,
        key,
        b"seat 0.5 400 0.5 0 0 0 1\ndrive 0 1 0 0.05 0.05 0\nplayer 10 0 50 0 0\n".to_vec(),
    );
    let mut legacy_game = open_default(&dir);
    assert!(!legacy_game.take_space_notices().is_empty());
    assert!(legacy_game.ring_constraint().is_some());
    drop(legacy_game);
    let _ = std::fs::remove_dir_all(&dir);
}

fn rewrite_note(dir: &Path, reg: &mw_world::Registry, key: SpaceKey, note: Vec<u8>) {
    let mut store = DirStore::open(dir, reg).unwrap();
    let (mut spaces, mut ledger, _) = Spaces::load(&mut store, reg).unwrap();
    spaces.get_mut(key).unwrap().set_note(note);
    store.begin_batch();
    spaces.save(&mut store, &mut ledger, reg).unwrap();
    store.flush().unwrap();
}

fn wait_loaded(game: &mut VoxelGame, at: BlockPos) {
    let idle = FrameInput::default();
    let (pos, vel) = (game.player().body.pos, game.player().body.vel);
    for _ in 0..500 {
        if game.block(at).is_some() {
            game.player_mut().body.pos = pos;
            game.player_mut().body.vel = vel;
            return;
        }
        game.frame(&idle, 0.0);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块未载入：{at:?}");
}
