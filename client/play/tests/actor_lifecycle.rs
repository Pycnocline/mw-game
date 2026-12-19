//! End-to-end G4 lifecycle test for base-layer passive actors:
//! deterministic stepping, interpolation, AABB raycast, chunk unload/reload,
//! and save/reopen persistence via `NameRemap`.

use mw_play::{encode_actor_names, VoxelGame, ACTORS_DOMAIN, ACTOR_NAMES_DOMAIN, WANDERER_KIND};
use mw_player::FrameInput;
use mw_runtime::{ActorBook, NameTable, Reader, Residency, StateStore};
use mw_save::{ChunkStore, DirStore};
use mw_stream::StreamConfig;
use std::path::PathBuf;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-play-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn warp(game: &mut VoxelGame, x: f32, y: f32, z: f32) {
    game.teleport(glam::Vec3::new(x, y, z));
    for _ in 0..120 {
        game.frame(&FrameInput::default(), 0.0);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn passive_actor_g4_lifecycle_and_name_remap_persistence() {
    let d = dir("actors-g4");
    let (persistent_id, saved_pose, saved_sim_ms) = {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        run(&mut g, 80);
        let feet = g.player().body.pos;
        let base_mm = [
            (feet.x * 1_000.0) as i32,
            (feet.y * 1_000.0) as i32,
            (feet.z * 1_000.0) as i32,
        ];
        let pid = g.spawn_passive_actor(base_mm, Residency::Persistent);
        let eid = g.spawn_passive_actor(
            [base_mm[0] + 1_000, base_mm[1], base_mm[2]],
            Residency::Ephemeral,
        );
        assert_eq!(g.active_actor_count(), 2);
        assert_eq!(g.parked_actor_count(), 0);

        // Step deterministically with integer milliseconds and verify interpolation.
        let moved = g.step_actors_ms(1_500);
        assert!(!moved.is_empty());
        let p_mid = g
            .actor_instances(0.5)
            .into_iter()
            .find(|a| a.id == pid)
            .expect("interpolated persistent actor");
        let p_end = g
            .actor_instances(1.0)
            .into_iter()
            .find(|a| a.id == pid)
            .expect("current persistent actor");
        assert_eq!(p_end.kind_name, WANDERER_KIND);
        let start_x = base_mm[0] as f32 / 1_000.0;
        let mid_expected = (start_x + p_end.pos[0]) * 0.5;
        assert!(
            (p_mid.pos[0] - mid_expected).abs() < 1e-3,
            "expected midpoint {mid_expected}, got {}",
            p_mid.pos[0]
        );

        // Verify AABB slab raycast hits the actor directly in front of the ray.
        let eye = [p_end.pos[0] - 2.0, p_end.pos[1] + 0.6, p_end.pos[2]];
        let hit = g.hit_actor(eye, [1.0, 0.0, 0.0], 4.0).expect("raycast hit");
        assert_eq!(hit.id, pid);
        assert_eq!(hit.kind_name, WANDERER_KIND);

        // Walk far away so the actor's chunk unloads: Ephemeral despawns, Persistent parks.
        let saved_pose = g.actor_record(pid).unwrap().pose;
        warp(&mut g, feet.x + 256.0, feet.y, feet.z + 256.0);
        assert_eq!(g.active_actor_count(), 0, "both actors leave active set");
        assert_eq!(
            g.parked_actor_count(),
            1,
            "only persistent actor stays parked"
        );
        assert!(g.actor_record(eid).is_none());

        // Walk back so the chunk reloads: Persistent actor resumes with exact pose.
        warp(&mut g, feet.x, feet.y, feet.z);
        // Chunk loading runs on worker threads; give a loaded machine time to finish.
        for _ in 0..600 {
            if g.active_actor_count() == 1 {
                break;
            }
            g.frame(&FrameInput::default(), 0.0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(g.active_actor_count(), 1);
        assert_eq!(g.parked_actor_count(), 0);
        let resumed = g.actor_record(pid).expect("persistent actor resumed");
        assert_eq!(resumed.pose, saved_pose);

        g.save().unwrap();
        (pid, saved_pose, g.actor_sim_ms())
    };

    let ro = DirStore::open_readonly(&d, &mw_world::Registry::new()).unwrap();
    assert!(ro.domain_file_name(ACTORS_DOMAIN).is_some());
    assert!(ro.domain_file_name("actor_names").is_some());
    drop(ro);

    // Rewrite saved actor name table with a prepended dummy entry and shift the saved
    // record's slot from 0 to 1, verifying NameRemap restores slot 1 -> base:wanderer (0).
    {
        let g_tmp = VoxelGame::new(2026, cfg()).unwrap();
        let mut store = DirStore::open(&d, g_tmp.registry()).unwrap();
        let remapped_table =
            NameTable::from_names(vec!["base:aardvark".into(), WANDERER_KIND.into()]).unwrap();
        let raw_book = store.read_state(ACTORS_DOMAIN).unwrap().unwrap();
        let mut r = Reader::new(&raw_book);
        let book = ActorBook::decode_mapped(&mut r, None).unwrap();
        assert_eq!(book.len(), 1);
        let mut shifted_bytes = raw_book.clone();
        // Record layout after header (version:u32, next_id:u64, active_len:u32 = 16 bytes):
        // id:u64 (bytes 16..24), kind_slot:u32 (bytes 24..28).
        shifted_bytes[24..28].copy_from_slice(&1u32.to_le_bytes());
        let mut vr = Reader::new(&shifted_bytes);
        let _ = ActorBook::decode_mapped(&mut vr, None).unwrap();

        store
            .write_state(ACTOR_NAMES_DOMAIN, &encode_actor_names(&remapped_table))
            .unwrap();
        store.write_state(ACTORS_DOMAIN, &shifted_bytes).unwrap();
        store.flush().unwrap();
    }

    let g = VoxelGame::open(Some(d.clone()), 999, cfg()).unwrap();
    assert_eq!(g.active_actor_count(), 1);
    assert_eq!(g.parked_actor_count(), 0);
    assert_eq!(g.actor_sim_ms(), saved_sim_ms);
    let restored = g
        .actor_record(persistent_id)
        .expect("restored via NameRemap");
    assert_eq!(restored.pose, saved_pose);
    assert_eq!(
        g.actor_kind_table().name(restored.kind),
        Some(WANDERER_KIND)
    );
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn actor_deltas_are_not_retained_unless_capture_is_enabled() {
    let mut g = VoxelGame::open(None, 2026, cfg()).unwrap();
    run(&mut g, 60);
    let feet = g.player().body.pos;
    let mm = [
        (feet.x * 1_000.0) as i32,
        (feet.y * 1_000.0) as i32,
        (feet.z * 1_000.0) as i32,
    ];
    g.spawn_passive_actor(mm, Residency::Persistent);
    // 默认不累积：无人 drain 跑很多帧也不留增量。
    run(&mut g, 400);
    assert!(g.drain_actor_deltas().is_empty());
    // 显式开启后，drain 契约照旧：先清空再累积，取走后为空。
    g.set_actor_delta_capture(true);
    run(&mut g, 30);
    assert!(!g.drain_actor_deltas().is_empty());
    assert!(g.drain_actor_deltas().is_empty());
    // 关闭会丢弃已积增量。
    run(&mut g, 30);
    g.set_actor_delta_capture(false);
    assert!(g.drain_actor_deltas().is_empty());
}
