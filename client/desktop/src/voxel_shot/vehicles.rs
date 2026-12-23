//! `MW_VEHICLES=种类,秒数[,每秒张数[,货物]]`：在平地上搭一辆现成的载具，坐上去开，从斜后方跟拍。
//!
//! 种类见 `mw_play::spaces::PRESETS`。每秒张数缺省为 1；连拍出来的可以合成录像。
//! 货物是方块名，出发前放在核心正上方的车顶上，例如 `base:crusher`。船会先挖一片水面。最后停车放回世界，再拍一张，看两边接不接得上。
//!
//! `MW_ABOARD=高度,时刻`：只给飞艇用，搭在这个高度，镜头站在舱里往前看，用来看云和舱内的关系。

use super::{view, SIZE};
use glam::{IVec3, Vec3};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::{FrameInput, MoveInput};
use mw_scene::scene::Frame;
use mw_stream::{LodRing, StreamConfig};
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};
use std::path::Path;

/// 场地正中，和 `rigs` 错开。
const BASE: IVec3 = IVec3::new(304, 0, 304);
const FPS: u32 = 60;

pub fn run(path: &Path, scene: &str, compat: bool, tier: Tier) -> Result<(), String> {
    let mut words = scene.split(',').map(str::trim);
    let kind = words.next().unwrap_or("car");
    let mut number = |or: u32| words.next().and_then(|w| w.parse().ok()).unwrap_or(or);
    let (seconds, rate) = (number(3), number(1).clamp(1, FPS));
    let cargo = words.next();
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    let cfg = StreamConfig {
        radius_h: 8,
        radius_v: 3,
        lod: vec![LodRing { from: 6, step: 2 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, None, 2026, cfg)?;
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, 8);
    let aboard = aboard()?;
    let hours = aboard.map_or(10., |(_, hours)| hours);
    game.player_mut().body.pos = glam::DVec3::new(f64::from(BASE.x), 200., f64::from(BASE.z));
    super::settle(&mut game, &mut gpu);
    let boat = kind == "boat";
    let ground = match aboard {
        Some((height, _)) => {
            game.allow_flight(true);
            game.set_flying(true);
            game.teleport(BASE.as_vec3().with_y(height as f32) + Vec3::new(0.5, 1., 24.5));
            // 悬空站不稳，等不到头；先等区块来了垫一小块石头，再落上去。
            for _ in 0..240 {
                let mut out = game.frame(&FrameInput::default(), 1. / 60.);
                view::upload(&mut gpu, &mut game, &mut out);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let stone = game.registry().lookup("base:stone").unwrap_or(AIR);
            for (x, z) in (-1..=1).flat_map(|x| (23..=25).map(move |z| (x, z))) {
                game.set_block(BlockPos::new(BASE.x + x, height, BASE.z + z), stone);
            }
            game.set_flying(false);
            super::settle(&mut game, &mut gpu);
            height
        }
        None => {
            let ground = game.player().body.pos.y.floor() as i32 + 2;
            field(&mut game, BASE.with_y(ground), boat);
            ground
        }
    };
    game.player_mut().body.pos.y = f64::from(ground) + 1.;
    super::settle(&mut game, &mut gpu);
    game.set_time_hours(hours);
    let at = BlockPos::new(BASE.x, ground - i32::from(boat), BASE.z);
    let core = game.build_vehicle(kind, at)?;
    if let Some(name) = cargo {
        let load = game.registry().lookup(name);
        let load = load.ok_or_else(|| format!("没有方块 {name}"))?;
        let above = (1..8).map(|y| core.offset([0, y, 0]));
        let roof = above
            .filter(|p| game.block(*p).is_some_and(|b| b != AIR))
            .last();
        game.set_block(roof.unwrap_or(core).offset([0, 1, 0]), load);
    }
    super::settle(&mut game, &mut gpu);
    let mut lens = Lens {
        name: path.with_extension(""),
        shots: 0,
        back: if kind == "airship" { 2.2 } else { 1. },
        moving: Default::default(),
        hours,
        aboard: aboard.is_some(),
    };
    let still = Vec3::new(core.x as f32 + 0.5, core.y as f32, core.z as f32 + 0.5);
    lens.take(&mut game, &mut gpu, still)?;
    let key = game.launch_vehicle(core)?;
    let flies = kind == "airship";
    for i in 0..seconds * FPS {
        let t = i as f32 / FPS as f32;
        let input = FrameInput {
            movement: MoveInput {
                forward: if t > 0.5 { 1. } else { 0. },
                right: if t > 2.0 && !flies { 0.6 } else { 0. },
                jump: flies || (kind == "plane" && t > 2.5),
                ..MoveInput::default()
            },
            ..FrameInput::default()
        };
        let mut out = game.frame(&input, 1. / FPS as f32);
        view::upload(&mut gpu, &mut game, &mut out);
        if (i + 1) % (FPS / rate) == 0 {
            let at = game.player().body.pos.as_vec3();
            lens.take(&mut game, &mut gpu, at)?;
        }
    }
    if let Some(p) = game.vehicle_pose(key) {
        eprintln!("{kind}：开到 {:?}，速度 {:?}", p.at, p.velocity);
    }
    let at = game.player().body.pos.as_vec3();
    game.leave_vehicle();
    for _ in 0..5 * FPS {
        let mut out = game.frame(&FrameInput::default(), 1. / FPS as f32);
        view::upload(&mut gpu, &mut game, &mut out);
    }
    match game.park_vehicle(key) {
        Ok(p) => eprintln!("停在 {p:?}"),
        Err(e) => eprintln!("没停下：{e}"),
    }
    super::settle(&mut game, &mut gpu);
    lens.take(&mut game, &mut gpu, at)
}

struct Lens {
    name: std::path::PathBuf,
    shots: u32,
    /// 镜头离得多远，倍数。
    back: f32,
    moving: crate::moving::Moving,
    hours: f32,
    /// 镜头在舱里，否则在斜后方。
    aboard: bool,
}

/// `MW_ABOARD` 的高度和时刻。
fn aboard() -> Result<Option<(i32, f32)>, String> {
    let Ok(text) = std::env::var("MW_ABOARD") else {
        return Ok(None);
    };
    let parts = text.split_once(',');
    parts
        .and_then(|(y, h)| Some((y.trim().parse().ok()?, h.trim().parse().ok()?)))
        .map(Some)
        .ok_or_else(|| format!("MW_ABOARD 的格式应为 高度,时刻：{text}"))
}

impl Lens {
    fn take(&mut self, game: &mut VoxelGame, gpu: &mut Renderer, on: Vec3) -> Result<(), String> {
        gpu.time_of_day = self.hours / 24.;
        let (eye, aim) = if self.aboard {
            let eye = on + Vec3::new(2.2, 2.6, 4.2);
            (eye, on + Vec3::new(-1.5, 2.6, -3.))
        } else {
            (on + Vec3::new(13., 7., 15.) * self.back, on + Vec3::Y)
        };
        let frame = Frame {
            up: Vec3::Y,
            eye: eye.into(),
            forward: (aim - eye).normalize(),
            seconds: self.shots as f32,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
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

/// 铺一片草地；开船时换成三格深的水。
fn field(game: &mut VoxelGame, base: IVec3, water: bool) {
    let id = |n: &str| game.registry().lookup(n).unwrap_or(AIR);
    let (grass, stone, wet) = (id("base:grass"), id("base:stone"), id("base:water"));
    let mut put = |x: i32, y: i32, z: i32, b: BlockId| {
        game.set_block(BlockPos::new(base.x + x, base.y + y, base.z + z), b);
    };
    for x in -40i32..=40 {
        for z in -60..=30 {
            let edge = x.abs() == 40 || z == -60 || z == 30;
            for y in -4..0 {
                let floor = if y == -1 { grass } else { stone };
                let deep = water && y > -4 && !edge;
                put(x, y, z, if deep { wet } else { floor });
            }
            for y in 0..22 {
                put(x, y, z, AIR);
            }
        }
    }
}
