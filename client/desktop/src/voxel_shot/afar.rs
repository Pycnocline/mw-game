//! `MW_FAR=160,600,1500` 配 `MW_FORGE`：熔星炉搭好以后，玩家走到离炉心这么远的地方各拍一张，
//! 并打出每帧花的处理器时间和画出的三角形数。视距换成游戏的缺省值，远处的真方块会卸载。

use super::ring::Reel;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use std::time::{Duration, Instant};

/// 视距和细节距离，区块。
const VIEW: (i32, i32) = (12, 7);
/// 等区块最多多少帧，连续多少帧没活儿才算加载完。
const PATIENCE: (u32, u32) = (30_000, 200);
/// 量多少帧。
const TIMED: u32 = 300;
/// 镜头比炉心低多少，格。
const LOW: f32 = 40.;

pub fn run(
    game: &mut VoxelGame,
    gpu: &mut Renderer,
    reel: &mut Reel,
    core: Vec3,
    far: &str,
) -> Result<(), String> {
    game.set_view_distance(VIEW.0, VIEW.1);
    super::view::fit_fog(gpu, VIEW.0);
    game.allow_flight(true);
    game.set_flying(true);
    for word in far.split(',') {
        let away: f32 = word.trim().parse().map_err(|_| "MW_FAR 要是数字")?;
        let eye = core + Vec3::new(0.45, 0., 0.89) * away - Vec3::Y * LOW;
        settle(game, gpu, reel, eye);
        crate::far_view::ready(gpu, game);
        let timed = Instant::now();
        let mut upload = Duration::ZERO;
        for _ in 0..TIMED {
            hold(game, eye);
            let mut out = game.frame(&FrameInput::default(), 1. / 60.);
            let start = Instant::now();
            super::view::upload(gpu, game, &mut out);
            upload += start.elapsed();
        }
        let whole = timed.elapsed() / TIMED;
        let look = [eye, (core - Vec3::Y * 10. - eye).normalize(), Vec3::Y];
        reel.shoot(game, gpu, look, &[])?;
        let (stats, prepare) = gpu.voxels().map_or_else(Default::default, |(v, _)| {
            (v.voxel_stats(), v.prepare_times().iter().sum::<Duration>())
        });
        eprintln!(
            "离炉心 {away} 格：每帧交网格 {:.3} 毫秒，选区块 {:.3} 毫秒，整帧推进 {:.2} 毫秒，{stats:?}",
            upload.as_secs_f64() * 1e3 / f64::from(TIMED),
            prepare.as_secs_f64() * 1e3,
            whole.as_secs_f64() * 1e3,
        );
    }
    Ok(())
}

fn hold(game: &mut VoxelGame, eye: Vec3) {
    let body = &mut game.player_mut().body;
    (body.pos, body.vel) = ((eye - Vec3::Y * 1.6).as_dvec3(), Vec3::ZERO);
}

fn settle(game: &mut VoxelGame, gpu: &mut Renderer, reel: &mut Reel, eye: Vec3) {
    let mut calm = 0;
    for _ in 0..PATIENCE.0 {
        hold(game, eye);
        let news = reel.step(game, gpu, &FrameInput::default());
        let s = game.stats();
        let busy = news || s.generating + s.meshing + s.lighting > 0;
        calm = if busy { 0 } else { calm + 1 };
        if calm >= PATIENCE.1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}
