//! #2487 损坏记录、未知版本、跨维度同号附着与合法拆除空间区分验收。
use mw_motion::{Quat, Seat};
use mw_play::{RingPlan, VoxelGame};
use mw_save::{ChunkStore, DirStore};
use mw_space_store::{SpaceKey, Spaces, Wrap};
use mw_space_walk::{encode_ring_state, Ring, RingSaveState, RING_NOTE_VERSION};
use mw_stream::StreamConfig;
use mw_world::BlockRegistry;
use std::path::{Path, PathBuf};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn rewrite_note(dir: &Path, reg: &mw_world::Registry, key: SpaceKey, note: Vec<u8>) {
    let mut store = DirStore::open(dir, reg).unwrap();
    let (mut spaces, mut ledger, _) = Spaces::load(&mut store, reg).unwrap();
    spaces.get_mut(key).unwrap().set_note(note);
    store.begin_batch();
    spaces.save(&mut store, &mut ledger, reg).unwrap();
    store.flush().unwrap();
}

#[test]
fn rejects_corrupt_motion_unknown_version_and_cross_dimension_ring() {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("mw-2487-strict-reject-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut game = VoxelGame::open(Some(dir.clone()), 2026, cfg()).unwrap();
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

    let mut store = DirStore::open(&dir, reg.as_ref()).unwrap();
    store
        .update_meta(|m| {
            m.records.insert(
                "player.motion".into(),
                "v=99 dim=base:main t=0 pos=0,0,0 vel=0,0,0 look=0,0 ground=0 crouch=0".into(),
            );
        })
        .unwrap();
    store.flush().unwrap();
    drop(store);
    assert!(VoxelGame::open(Some(dir.clone()), 2026, cfg()).is_err());

    let mut store = DirStore::open(&dir, reg.as_ref()).unwrap();
    store
        .update_meta(|m| {
            m.records.remove("player.motion");
        })
        .unwrap();
    store.flush().unwrap();
    drop(store);

    let wrong_dim_note = encode_ring_state(&RingSaveState {
        version: RING_NOTE_VERSION,
        ring: Ring {
            seat: Seat {
                at: [0.5, 400.0, 0.5],
                turn: Quat::IDENTITY,
            },
            drive: Ring::drive_between_periods(0, 15.0, 15.0, 0),
        },
        time_ms: Some(0),
        dim: Some("pack:other".into()),
        player: None,
        extensions: Vec::new(),
        migrated_from_legacy: false,
        unrecovered_fields: Vec::new(),
    });
    rewrite_note(&dir, &reg, key, wrong_dim_note);
    assert!(VoxelGame::open(Some(dir.clone()), 2026, cfg()).is_err());

    let mut sp = Spaces::new();
    let removed = sp.create(Wrap::new(480, 80));
    sp.remove(removed);
    assert!(sp.is_removed(removed));
    assert!(!sp.is_removed(SpaceKey(99)));
    let _ = std::fs::remove_dir_all(&dir);
}
