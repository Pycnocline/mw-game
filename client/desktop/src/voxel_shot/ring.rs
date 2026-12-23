//! `MW_RING=秒数[,每秒张数]`：放一座大环，先从地面看全貌，再传送上去往前跑，用玩家自己的镜头连拍。
//! 每秒张数缺省为 1；连拍出来的可以合成录像。最后低头挖一格，看线框和裂纹。

use super::{view, SIZE};
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::{FrameInput, MoveInput, ViewMode};
use mw_scene::scene::{Cube, Frame};
use mw_stream::{LodRing, StreamConfig};
use std::path::{Path, PathBuf};
use std::time::Duration;

const FPS: u32 = 60;
/// 后台建整座网格最多等多少帧。
const PATIENCE: u32 = 3000;

pub fn run(path: &Path, scene: &str, compat: bool, tier: Tier, time: f32) -> Result<(), String> {
    let mut words = scene.split(',').map(str::trim);
    let mut number = |or: u32| words.next().and_then(|w| w.parse().ok()).unwrap_or(or);
    let (seconds, rate) = (number(6), number(1).clamp(1, FPS));
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    gpu.time_of_day = time;
    let cfg = StreamConfig {
        radius_h: 12,
        radius_v: 6,
        lod: vec![LodRing { from: 6, step: 2 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, None, 2026, cfg)?;
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, 12);
    super::settle(&mut game, &mut gpu);
    game.spawn_garden_ring()?;
    let mut reel = Reel::new(path);
    game.player_mut().look.yaw = 0.0;
    game.player_mut().look.pitch = 0.62;
    let idle = FrameInput::default();
    let mut built = false;
    for _ in 0..PATIENCE {
        built |= reel.step(&mut game, &mut gpu, &idle);
        if built {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if !built {
        return Err("大环的网格一直没建好".into());
    }
    // 网格分几十帧送完。
    for _ in 0..FPS * 2 {
        reel.step(&mut game, &mut gpu, &idle);
    }
    reel.take(&mut game, &mut gpu, &idle)?;

    game.teleport(game.ring_landing().ok_or("大环不见了")?);
    for _ in 0..PATIENCE {
        reel.step(&mut game, &mut gpu, &idle);
        if !game.teleporting() && game.on_space().is_some() && game.player().body.on_ground {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    game.player_mut().look.pitch = 0.0;
    // 朝环的前进方向跑。
    game.player_mut().look.yaw = std::f32::consts::FRAC_PI_4;
    let run = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            sprint: true,
            ..MoveInput::default()
        },
        ..idle
    };
    for i in 0..seconds * FPS {
        if (i + 1) % (FPS / rate) == 0 {
            reel.take(&mut game, &mut gpu, &run)?;
        } else {
            reel.step(&mut game, &mut gpu, &run);
        }
    }
    eprintln!("跑了 {seconds} 秒，在环上：{:?}", game.on_space());
    game.player_mut().look.pitch = -0.9;
    reel.step(&mut game, &mut gpu, &idle);
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
    for _ in 0..12 {
        reel.step(&mut game, &mut gpu, &dig);
    }
    reel.take(&mut game, &mut gpu, &dig)
}

/// 连拍：推进游戏，一张张存成带序号的图。
pub(super) struct Reel {
    name: PathBuf,
    shots: u32,
    frames: u32,
    moving: crate::moving::Moving,
    /// 用哪种视角拍，第三人称时画出自己。
    pub(super) view: ViewMode,
}

impl Reel {
    pub(super) fn new(path: &Path) -> Self {
        Self {
            name: path.with_extension(""),
            shots: 0,
            frames: 0,
            moving: crate::moving::Moving::default(),
            view: ViewMode::First,
        }
    }

    /// 推进一帧，返回大环有没有送来网格。
    pub(super) fn step(
        &mut self,
        game: &mut VoxelGame,
        gpu: &mut Renderer,
        input: &FrameInput,
    ) -> bool {
        let mut out = game.frame(input, 1.0 / FPS as f32);
        self.frames += 1;
        view::upload(gpu, game, &mut out)
    }

    /// 推进一帧，用玩家的镜头拍下来。
    pub(super) fn take(
        &mut self,
        game: &mut VoxelGame,
        gpu: &mut Renderer,
        input: &FrameInput,
    ) -> Result<(), String> {
        let mut out = game.frame(input, 1.0 / FPS as f32);
        self.frames += 1;
        view::upload(gpu, game, &mut out);
        let me = game.own_person(false);
        let (seen, unseen) = match self.view {
            ViewMode::First => (Vec::new(), Some(me)),
            _ => (vec![me], None),
        };
        self.moving.people = crate::moving::People {
            seen,
            unseen,
            holding: Default::default(),
        };
        gpu.add_turned(&view::space_marks(game));
        view::set_crack(gpu, &out, game);
        let level = (game.player().look.direction(), Vec3::Y);
        let (forward, up) = game.space_view().unwrap_or(level);
        let marks = view::marks(&out, game);
        let (eye, forward) = game.render_view(self.view, out.camera.eye, forward);
        self.shoot(game, gpu, [eye.as_vec3(), forward, up], &marks)
    }

    /// 不推进，从给定的位置、前方和上方拍一张。
    pub(super) fn shoot(
        &mut self,
        game: &mut VoxelGame,
        gpu: &mut Renderer,
        [eye, forward, up]: [Vec3; 3],
        marks: &[Cube],
    ) -> Result<(), String> {
        let frame = Frame {
            eye: eye.into(),
            forward,
            up,
            seconds: self.frames as f32 / FPS as f32,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: marks,
            fov: 0.0,
            far: game.giant_reach(eye),
        };
        self.moving.draw(gpu, game, &[], &frame);
        let ctx = egui::Context::default();
        let size = egui::vec2(SIZE[0] as f32, SIZE[1] as f32);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let full = ctx.run_ui(raw, |_| {});
        let file = format!("{}-{:04}.png", self.name.display(), self.shots);
        self.shots += 1;
        gpu.draw(&frame, &ctx, full, Some(Path::new(&file)))
    }
}
