//! 物理状态域的存读与旧档首次打开：`base_physics` 随世界同代保存，字节与域编码一致；
//! 没有该域的旧档在首个会话里按坐标重建待查队列。

use mw_mod_physics::{decode_v1, encode_v1};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_save::{DirStore, StateStore};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::PathBuf;

const DOMAIN: &str = "base_physics";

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

fn run(g: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 1.0 / 64.0);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 脚边半空里的一格：（沙的位置，正下方的地面格）。
fn mid_air(g: &VoxelGame) -> (BlockPos, BlockPos) {
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as i32 + 2, f.z.floor() as i32);
    let ground = (0..f.y.floor() as i32 + 5)
        .rev()
        .map(|y| BlockPos::new(x, y, z))
        .find(|&p| g.block(p).is_some_and(|b| b != AIR))
        .expect("脚下有地面");
    (BlockPos::new(x, ground.y + 4, z), ground)
}

fn saved(g: &mut VoxelGame) -> Option<Vec<u8>> {
    g.with_save_store(|s| s.read_state(DOMAIN).unwrap())
        .unwrap()
}

#[test]
fn the_physics_domain_is_saved_with_the_world_and_resumes_a_half_finished_fall() {
    let d = dir("physics-save");
    let (sand_at, ground, bytes) = {
        let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
        run(&mut g, 300);
        let (sand_at, ground) = mid_air(&g);
        let sand = g.registry().lookup("base:sand").unwrap();
        g.set_block(sand_at, sand);
        // 只走一小段：沙在下落途中，队列里还有它。
        for _ in 0..5 {
            g.frame(&FrameInput::default(), 1.0 / 64.0);
        }
        assert!(g.physics_progress().pending_fall > 0);
        g.save().unwrap();
        let bytes = saved(&mut g).expect("保存了物理状态域");
        let state = decode_v1(&bytes).expect("域编码可读");
        assert_eq!(encode_v1(&state), bytes, "编码往返一致");
        assert!(state.pending_gravity() > 0);
        (sand_at, ground, bytes)
    };
    let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    run(&mut g, 300);
    let sand = g.registry().lookup("base:sand").unwrap();
    let landed = g.block(ground.offset([0, 1, 0])) == Some(sand);
    assert!(landed, "读档后沙接着落到地上");
    assert_eq!(g.block(sand_at), Some(AIR));
    assert!(!bytes.is_empty());
    drop(g);
    let _ = std::fs::remove_dir_all(d);
}

/// 保存一个“沙悬在半空、物理队列里没有它”的世界：改了方块但还没走过一帧就存档。
fn hanging_sand_world(name: &str, keep_domain: bool) -> (PathBuf, BlockPos, BlockPos) {
    let d = dir(name);
    let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    run(&mut g, 300);
    let (sand_at, ground) = mid_air(&g);
    let sand = g.registry().lookup("base:sand").unwrap();
    g.set_block(sand_at, sand);
    g.save().unwrap();
    let registry = g.registry_arc();
    drop(g);
    if !keep_domain {
        // 旧版没有这个域：关游戏后（关闭时会再存一次）直接从存档里删掉它，留着 `runtime_local` 等旧域。
        let mut store = DirStore::open(&d, &*registry).unwrap();
        store.remove_state(DOMAIN).unwrap();
        assert!(store.read_state(DOMAIN).unwrap().is_none(), "域已删除");
        assert!(store.read_state("runtime_local").unwrap().is_some());
    }
    (d, sand_at, ground)
}

#[test]
fn a_legacy_save_without_the_physics_domain_rebuilds_its_queues_on_first_open() {
    let (d, sand_at, ground) = hanging_sand_world("physics-legacy", false);
    let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    run(&mut g, 400);
    let sand = g.registry().lookup("base:sand").unwrap();
    assert_eq!(
        g.block(sand_at),
        Some(AIR),
        "旧档的悬空沙被重建的队列发现并落下"
    );
    assert_eq!(g.block(ground.offset([0, 1, 0])), Some(sand));
    // 首次打开保存后，物理域就有了，以后不再按旧档重建。
    g.save().unwrap();
    assert!(saved(&mut g).is_some());
    drop(g);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_save_that_has_the_domain_is_not_rebuilt_again() {
    let (d, sand_at, _) = hanging_sand_world("physics-not-legacy", true);
    let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    run(&mut g, 400);
    let sand = g.registry().lookup("base:sand").unwrap();
    assert_eq!(
        g.block(sand_at),
        Some(sand),
        "域存在就以它为准，队列没有的不凭空补"
    );
    drop(g);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn steps_owed_when_saving_are_not_replayed_in_the_next_session() {
    let d = dir("physics-backlog");
    {
        let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
        // 大步快进：一帧半分钟，物理一帧最多补四步，其余都欠着。
        for _ in 0..4 {
            g.frame(&FrameInput::default(), 30.0);
        }
        g.save().unwrap();
        let state = decode_v1(&saved(&mut g).unwrap()).unwrap();
        assert!(state.owed_fluid_ms() > 1000, "存档时确实欠着步数");
    }
    let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    g.save().unwrap();
    let state = decode_v1(&saved(&mut g).unwrap()).unwrap();
    assert!(state.owed_fluid_ms() < 50 && state.owed_fall_ms() < 60);
    drop(g);
    let _ = std::fs::remove_dir_all(d);
}
