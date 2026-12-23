//! 拍一段连续画面，查闪烁和抽动：静止图看不出来。时刻、天气和风都照真实时间走。

use super::take::{camera, render, tagged, SETTLED};
use crate::voxel_view::WeatherView;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::{VistaView, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::mood::Mood;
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
}

impl Film {
    /// `MW_FILM=帧数:每秒帧数:每秒前进格数:每秒转头度数:抬高格数`，后面几项可以不写。
    pub fn from_env() -> Result<Option<Self>, String> {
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
        }))
    }

    /// 先画一段攒历史，再逐帧存成 `路径-000.png` 起。
    pub fn shoot(
        &self,
        (gpu, game, weather): (&mut Renderer, &mut VoxelGame, &mut WeatherView),
        at: &VistaView,
        size: [u32; 2],
        temporal: bool,
        path: &Path,
    ) -> Result<(), String> {
        weather.dry = at.dry;
        game.set_time_frozen(false);
        let mut moving = crate::moving::Moving::default();
        let warm = if temporal { SETTLED } else { 0 };
        for i in 0..warm + self.frames {
            let t = (i as f32 - warm as f32) / self.rate;
            let mut out = game.frame(&FrameInput::default(), 1. / self.rate);
            let cubes = super::carts(game);
            let mut frame = camera(at, &cubes, (0., 0.));
            let ahead = (frame.forward * Vec3::new(1., 0., 1.)).normalize_or_zero();
            frame.eye += (ahead * self.pace * t + Vec3::Y * self.lift).as_dvec3();
            frame.forward =
                glam::Quat::from_rotation_y(-(self.turn * t).to_radians()) * frame.forward;
            frame.seconds = t;
            // 和游戏一样每帧送：换渲染原点后体素网格要重写。
            out.camera.eye = frame.eye.as_vec3();
            crate::voxel_view::upload(gpu, game, &mut out);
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
            render(gpu, &frame, size, if kept { &file } else { path })?;
        }
        Ok(())
    }
}
