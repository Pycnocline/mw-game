//! 生命类测试共用：临时目录、等玩家站稳、瞄准、背包。
use super::common::cfg;
use glam::Vec3;
use mw_items::{ItemRegistry, PlayerInv};
use mw_play::{default_items, VoxelGame};
use mw_player::FrameInput;
use mw_world::BlockPos;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static SEQ: AtomicU64 = AtomicU64::new(0);

pub fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-life-run-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

pub fn sandbox(dir: Option<PathBuf>, seed: i64) -> VoxelGame {
    VoxelGame::open(dir, seed, cfg()).unwrap()
}

pub fn settle(g: &mut VoxelGame) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let loaded = |g: &VoxelGame| {
        let p = g.player().body.pos;
        let cell = BlockPos::new(
            p.x.floor() as i32,
            p.y.floor() as i32 - 1,
            p.z.floor() as i32,
        );
        g.block(cell).is_some()
    };
    while Instant::now() < deadline && !(g.player().body.on_ground && !g.teleporting() && loaded(g))
    {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub fn aim_at(g: &mut VoxelGame, target: BlockPos) {
    let eye = g.player().body.pos.as_vec3() + Vec3::Y * g.player().cfg.eye_height;
    // 瞄实际形状的中心：门、半砖这类薄方块，格子中心处可能是空的。
    let (min, max) = g.outline_groups([target.x, target.y, target.z])[0][0];
    let mid = Vec3::from(min).lerp(Vec3::from(max), 0.5);
    let dir =
        (Vec3::new(target.x as f32, target.y as f32, target.z as f32) + mid - eye).normalize();
    g.player_mut().look.yaw = dir.x.atan2(-dir.z);
    g.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

pub fn bag() -> (ItemRegistry, PlayerInv) {
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    (items, inv)
}

pub fn click() -> FrameInput {
    FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    }
}
