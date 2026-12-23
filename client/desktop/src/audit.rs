//! `--audit 目录`：无窗口自查。按场景驱动真实的单机界面与世界，逐项截图并写出 `REPORT.md`。
//!
//! 每个场景都走和玩家一样的路径（瞄准、右键、按 E），不直接调用内部接口，
//! 所以“放不下、打不开、窗口空白”这类问题会表现为报告里的失败行。
//! 有任何失败行时以非零状态退出，供发版前的工作流拦截。
//!
//! 环境变量：`MW_AUDIT_SEED` 种子（默认 7），`MW_AUDIT_ONLY=casting` 只跑砂床一段，
//! `MW_AUDIT_ONLY=blocks` 只跑放置和右键，`MW_AUDIT_ONLY=hall` 只跑照图纸搭厂房，
//! `MW_AUDIT_ONLY=parts` 只跑大型设备逐件右键。`MW_AUDIT_SAVE=目录` 改为打开自动代玩留下的存档，
//! 逐台走到它摆下的设备跟前截图、开窗；存档会被写入，先复制一份再用。

use crate::{voxel_ui::VoxelUi, voxel_view as view};
use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_stream::StreamConfig;
use std::path::{Path, PathBuf};

mod blocks;
mod casting;
#[cfg(feature = "factory")]
mod hall;
mod parts;
mod place;
mod scenes;
mod tour;

/// 等区块可读后再改方块，改动才不会被悄悄丢掉。
pub(crate) fn put(
    game: &mut VoxelGame,
    at: mw_world::BlockPos,
    id: mw_world::BlockId,
) -> Result<(), String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while game.block(at).is_none() {
        if std::time::Instant::now() > deadline {
            return Err(format!("区块迟迟未加载：{},{},{}", at.x, at.y, at.z));
        }
        game.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    game.set_block(at, id);
    Ok(())
}

const SIZE: [u32; 2] = [1280, 800];

/// 驱动游戏、界面和渲染器的一次自查会话。
pub(crate) struct Audit {
    pub game: VoxelGame,
    pub vui: VoxelUi,
    pub gpu: Renderer,
    pub dir: PathBuf,
    /// 报告行：`ok` 或 `FAIL` 开头。
    pub lines: Vec<String>,
    pub fails: usize,
    pub time: f32,
    /// 掉落物、生物和机器的立体造型，和正式客户端走同一条路。
    moving: crate::moving::Moving,
    /// 字体只装一次，窗口才画得出汉字。
    pub ctx: egui::Context,
}

impl Audit {
    pub fn ok(&mut self, what: &str) {
        self.lines.push(format!("- ok　{what}"));
    }

    pub fn fail(&mut self, what: &str) {
        self.fails += 1;
        self.lines.push(format!("- **FAIL**　{what}"));
    }

    pub fn check(&mut self, good: bool, what: &str) {
        if good {
            self.ok(what)
        } else {
            self.fail(what)
        }
    }

    /// 推进一帧（含界面逻辑与网格上传）。
    pub fn frame(&mut self, input: &FrameInput) -> mw_play::FrameOutput {
        let mut out = self.vui.frame(&mut self.game, input, 1. / 60.);
        view::upload(&mut self.gpu, &mut self.game, &mut out);
        view::set_environment(&mut self.gpu, &out.environment);
        out
    }

    pub fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(&FrameInput::default());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// 把世界时钟拨到 `hours`（0..24）并冻结，渲染与光照都按游戏里的时刻走。
    pub fn set_hour(&mut self, hours: f32) {
        self.game.set_time_hours(hours);
        self.game.set_time_frozen(true);
        self.time = hours / 24.;
        self.idle(3);
    }

    /// 等区块与光照流水线空闲、玩家站稳。
    pub fn settle(&mut self) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let mut calm = 0;
        while std::time::Instant::now() < deadline && calm < 20 {
            let out = self.frame(&FrameInput::default());
            let s = self.game.stats();
            let busy =
                s.generating + s.meshing + s.lighting > 0 || !self.game.player().body.on_ground;
            calm = if out.meshes.is_empty() && !busy {
                calm + 1
            } else {
                0
            };
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// 把视线转向 `target`。
    pub fn aim(&mut self, target: Vec3) {
        let eye = self.game.player().body.pos + glam::DVec3::Y * 1.62;
        let d = (target.as_dvec3() - eye).as_vec3().normalize_or_zero();
        let look = &mut self.game.player_mut().look;
        look.yaw = d.x.atan2(-d.z);
        look.pitch = d.y.asin();
    }

    /// 按一个界面键并立刻让界面处理掉（否则事件会留到下一次绘制才生效）。
    pub fn press(&mut self, key: mw_ui::Key) {
        self.vui.ui.push_events([mw_ui::UiEvent::Key(key)]);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(SIZE[0] as f32, SIZE[1] as f32),
            )),
            ..Default::default()
        };
        let ctx = self.ctx.clone();
        let _ = self.vui.run(&mut self.game, &ctx, raw, &|_| {});
        let _ = self.vui.take_actions();
    }

    /// 画一帧界面并存成 PNG；返回文件名。
    pub fn shot(&mut self, name: &str) -> Result<(), String> {
        let out = self.frame(&FrameInput::default());
        self.gpu.time_of_day = self.time;
        let ctx = self.ctx.clone();
        let rect =
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(SIZE[0] as f32, SIZE[1] as f32));
        let frame = Frame {
            eye: out.camera.eye,
            forward: self.game.player().look.direction(),
            up: Vec3::Y,
            seconds: 0.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        let actors = self.game.actor_instances(1.);
        self.moving
            .draw(&mut self.gpu, &mut self.game, &actors, &frame);
        // 同一个上下文先跑两遍：第一遍让界面按窗口大小重排，第二遍才是最终画面。
        for _ in 0..2 {
            let raw = egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            let full = self.vui.run(&mut self.game, &ctx, raw, &|_| {});
            let path = self.dir.join(format!("{name}.png"));
            self.gpu.draw(&frame, &ctx, full, Some(&path))?;
        }
        self.lines.push(format!("  - 截图 `{name}.png`"));
        Ok(())
    }
}

fn open_audit(
    dir: &Path,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
) -> Result<Audit, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    let cfg = StreamConfig {
        radius_h: 6,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let seed = std::env::var("MW_AUDIT_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7);
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let game = match tour::save_dir() {
        Some(save) => VoxelGame::open_with(&models, Some(save), seed, cfg)?,
        None => VoxelGame::open_with_preset(
            &models,
            None,
            seed,
            cfg,
            WorldProfile::stable(),
            PackConfig::default(),
            "flat",
        )?,
    };
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, 6);
    let vui = VoxelUi::in_world(&game)?;
    let ctx = egui::Context::default();
    crate::storage::fonts(&ctx);
    Ok(Audit {
        game,
        vui,
        gpu,
        dir: dir.to_path_buf(),
        lines: Vec::new(),
        fails: 0,
        time: 0.5,
        moving: Default::default(),
        ctx,
    })
}

pub fn run(dir: &Path, compat: bool, tier: mw_graphics::voxel::pack::Tier) -> Result<(), String> {
    let mut a = open_audit(dir, compat, tier)?;
    a.settle();
    match tour::save_dir() {
        Some(save) => tour::all(&mut a, &save)?,
        None => scenes::all(&mut a)?,
    }
    let mut text = String::from("# 自查报告\n\n");
    text += &format!("失败 {} 项。\n\n", a.fails);
    text += &a.lines.join("\n");
    text.push('\n');
    std::fs::write(dir.join("REPORT.md"), &text).map_err(|e| e.to_string())?;
    println!("{text}");
    if a.fails > 0 {
        return Err(format!("自查有 {} 项失败", a.fails));
    }
    Ok(())
}
