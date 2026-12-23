//! `MW_CLIMB=150,300,600[;张数]`：玩家飞到出生点上方这些高度，往下看各拍一张；给了张数，
//! 就再从最低的高度慢慢爬到最高，沿途连拍这么多张。视距和游戏缺省一样，脚下的地面会超出竖直加载范围。

use super::ring::Reel;
use super::{view, SIZE};
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use std::path::Path;
use std::time::Duration;

/// 视距和细节距离，区块。
const VIEW: (i32, i32) = (12, 7);
/// 等区块最多多少帧。
const PATIENCE: u32 = 30_000;
/// 连续这么多帧没有活儿才算加载完。
const CALM: u32 = 30;

pub fn run(path: &Path, plan: &str, compat: bool, tier: Tier, time: f32) -> Result<(), String> {
    let (heights, shots) = plan.split_once(';').unwrap_or((plan, "0"));
    let heights: Option<Vec<f32>> = heights.split(',').map(|h| h.trim().parse().ok()).collect();
    let heights = heights.ok_or("MW_CLIMB 的高度要是数字")?;
    let shots: u32 = shots
        .trim()
        .parse()
        .map_err(|_| "MW_CLIMB 的张数要是数字")?;
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    gpu.time_of_day = time;
    let cfg = StreamConfig {
        radius_h: VIEW.0,
        lod: mw_stream::rings_for(VIEW.0, VIEW.1),
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&crate::voxel_pack::models().0, None, 2026, cfg)?;
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, VIEW.0);
    super::settle(&mut game, &mut gpu);
    let ground = game.player().body.pos;
    game.allow_flight(true);
    game.set_flying(true);
    let mut reel = Reel::new(path);
    let mut at = |game: &mut VoxelGame, height: f32| {
        let player = game.player_mut();
        player.body.pos = ground + glam::DVec3::Y * f64::from(height);
        player.body.vel = Vec3::ZERO;
        let mut calm = 0;
        for _ in 0..PATIENCE {
            let news = reel.step(game, &mut gpu, &FrameInput::default());
            let s = game.stats();
            let busy = news || s.generating + s.meshing + s.lighting > 0;
            calm = if busy { 0 } else { calm + 1 };
            if calm >= CALM {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        crate::top_effects::ready(&mut gpu, game);
        let eye = game.player().body.pos.as_vec3() + Vec3::Y * 1.6;
        let down = Vec3::new(0.3, -1., 0.).normalize();
        reel.shoot(game, &mut gpu, [eye, down, Vec3::X], &[])
    };
    for &height in &heights {
        at(&mut game, height)?;
    }
    let low = heights.iter().copied().fold(f32::MAX, f32::min);
    let high = heights.iter().copied().fold(0., f32::max);
    for i in 0..shots {
        let part = i as f32 / shots.saturating_sub(1).max(1) as f32;
        at(&mut game, low + (high - low) * part)?;
    }
    Ok(())
}
