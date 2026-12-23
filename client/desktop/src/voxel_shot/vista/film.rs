//! 拍一段连续画面，查闪烁和抽动：静止图看不出来。时刻、天气和风都照真实时间走。

use super::myself::Myself;
use super::take::{camera, tagged, SETTLED};
use super::Shot;
use crate::blast_view::BlastView;
use crate::voxel_view::WeatherView;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::{VistaView, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::mood::Mood;
use mw_ui::settings::Settings;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::path::Path;

/// 一段连续画面：机位匀速前进和转头，云、草和水照真实时间走。看闪烁和抽动用。
pub struct Film {
    frames: u32,
    rate: f32,
    /// 每秒前进多少格、转多少度。
    pace: f32,
    turn: f32,
    /// 比机位高多少格。
    lift: f32,
    /// 开拍时点着这一格的炸药，连锁每秒传几格。
    fuse: Option<([i32; 3], u16)>,
    /// 每秒低头多少度，低到 [`BOWED`] 为止。
    bow: f32,
    swaps: Vec<Swap>,
}

/// 拍到第几秒，把一格换成另一种方块：开灯、关灯。
struct Swap {
    at: BlockPos,
    block: BlockId,
    second: f32,
}

/// 低头最多低多少度。
const BOWED: f32 = 20.;

/// 点着之后多久起爆，毫秒。
const FUSE_MS: u64 = 1200;

impl Film {
    /// `MW_FILM=帧数:每秒帧数:每秒前进格数:每秒转头度数:抬高格数:每秒低头度数`，后面几项可以不写。
    pub fn from_env(game: &VoxelGame) -> Result<Option<Self>, String> {
        let Ok(text) = std::env::var("MW_FILM") else {
            return Ok(None);
        };
        let parts: Option<Vec<f32>> = text.split(':').map(|v| v.parse().ok()).collect();
        let parts = parts.ok_or_else(|| format!("MW_FILM 里要全是数字：{text}"))?;
        let part = |i: usize, usual: f32| parts.get(i).copied().unwrap_or(usual);
        Ok(Some(Self {
            frames: part(0, 0.) as u32,
            rate: part(1, 60.).max(1.),
            pace: part(2, 0.),
            turn: part(3, 0.),
            lift: part(4, 0.),
            fuse: fuse()?,
            bow: part(5, 0.),
            swaps: swaps(game)?,
        }))
    }

    /// 先画一段攒历史，再逐帧存成 `路径-000.png` 起。
    pub fn shoot(
        &self,
        (gpu, game, weather): (&mut Renderer, &mut VoxelGame, &mut WeatherView),
        at: &VistaView,
        shot: Shot,
        path: &Path,
    ) -> Result<(), String> {
        weather.dry = at.dry;
        game.set_time_frozen(false);
        let mut moving = crate::moving::Moving::default();
        let myself = Myself::from_env(at);
        let (mut blasts, settings) = (BlastView::default(), Settings::default());
        let warm = if shot.temporal { SETTLED } else { 0 };
        for i in 0..warm + self.frames {
            let t = (i as f32 - warm as f32) / self.rate;
            if let Some((at, speed)) = self.fuse.filter(|_| i == warm) {
                game.set_blast_speed(speed);
                game.ignite_charges(&[at], FUSE_MS);
            }
            for s in &self.swaps {
                if t >= s.second && t - 1. / self.rate < s.second {
                    game.set_block(s.at, s.block);
                }
            }
            let mut out = game.frame(&FrameInput::default(), 1. / self.rate);
            let cubes = super::carts(game);
            let mut frame = camera(at, &cubes, (0., 0.));
            let ahead = (frame.forward * Vec3::new(1., 0., 1.)).normalize_or_zero();
            frame.eye += (ahead * self.pace * t + Vec3::Y * self.lift).as_dvec3();
            if let Some(me) = &myself {
                frame.eye += me.offset(t).as_dvec3();
                moving.people = me.people(game, t);
            }
            frame.forward =
                glam::Quat::from_rotation_y(-(self.turn * t).to_radians()) * frame.forward;
            let bow = (self.bow * t.max(0.)).min(BOWED).to_radians();
            let side = frame.forward.cross(Vec3::Y).normalize_or_zero();
            frame.forward = glam::Quat::from_axis_angle(side, -bow) * frame.forward;
            frame.seconds = t;
            // 和游戏一样每帧送：换渲染原点后体素网格要重写。
            out.camera.eye = frame.eye;
            crate::voxel_view::upload(gpu, game, &mut out);
            let level = [frame.eye.as_vec3(), frame.forward];
            blasts.update(game, &out.fx_events, &settings, level, 1. / self.rate);
            frame.forward = blasts.shake(&settings, frame.forward, frame.up);
            moving.debris = blasts.meshes(game);
            // 机器、掉落物和生物也跟着动。
            moving.draw(gpu, game, &[], &frame);
            weather.update(gpu, game, frame.eye.as_vec3(), 1. / self.rate);
            if let Some(sky) = gpu.voxels().and_then(|(v, _)| v.sky_override.as_mut()) {
                let [dust, heaps, veils] = at.mood;
                sky.mood = Mood {
                    dust,
                    heaps,
                    veils,
                    moon: at.moon,
                };
            }
            let kept = i >= warm;
            let file = tagged(path, &format!("-{:03}", i.saturating_sub(warm)));
            shot.render(gpu, &frame, if kept { &file } else { path })?;
        }
        Ok(())
    }
}

/// `MW_FUSE=x,y,z:每秒几格`：开拍时点着那里的炸药，后一项不写用默认的连锁速度。
fn fuse() -> Result<Option<([i32; 3], u16)>, String> {
    let Ok(text) = std::env::var("MW_FUSE") else {
        return Ok(None);
    };
    let (place, speed) = text.split_once(':').unwrap_or((&text, "4"));
    let place: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
    let fuse = place.try_into().ok().zip(speed.parse().ok());
    fuse.map(Some)
        .ok_or_else(|| format!("MW_FUSE 的格式应为 x,y,z:每秒几格：{text}"))
}

/// `MW_SWAP=x,y,z,方块名,第几秒`，多个用分号隔开；方块名写 `air` 是拿掉。
fn swaps(game: &VoxelGame) -> Result<Vec<Swap>, String> {
    let text = std::env::var("MW_SWAP").unwrap_or_default();
    let one = |text: &str| {
        let parts: Vec<&str> = text.split(',').collect();
        let [x, y, z, name, second] = parts[..] else {
            return None;
        };
        let at = BlockPos::new(x.parse().ok()?, y.parse().ok()?, z.parse().ok()?);
        let block = game.registry().lookup(&format!("base:{name}"))?;
        let second = second.parse().ok()?;
        Some(Swap { at, block, second })
    };
    let list = text.split(';').filter(|s| !s.is_empty());
    list.map(|s| one(s).ok_or_else(|| format!("MW_SWAP 看不懂：{s}")))
        .collect()
}
