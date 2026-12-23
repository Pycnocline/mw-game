//! 用游戏自己的世界生成、材质和天气录超分训练序列。验收景观走另一条入口，这里不读任何存档。
//!
//! `MW_DATASET=目录` 开启，`MW_SEED` 定世界、机位、时刻和天气，`MW_DATASET_SPOTS` 是一个世界里拍几处，
//! `MW_SIZE` 是输出画幅，`MW_STEPS` 是每段帧数。

use super::{demos, machines, view, yard};
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_lab_reconstruction::{export_world, Settings, WorldClip};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::scene::Frame;
use mw_stream::StreamConfig;
use std::cell::RefCell;
use std::path::Path;
use std::time::{Duration, Instant};

/// 视距（区块）。
const RADIUS: i32 = 7;
/// 每处搭不搭样板。空名是只看地形。
const STAGES: [&str; 10] = [
    "land", "land", "land", "yard", "blocks", "glass", "surfaces", "machines", "lights", "water",
];

/// 只为可复现，不求统计质量。
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((n ^ (n >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }

    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[(self.next() * all.len() as f32) as usize % all.len()]
    }
}

/// 等区块加载完。玩家在飞行，不会掉下去。
fn load(game: &mut VoxelGame, gpu: &mut Renderer) {
    let deadline = Instant::now() + Duration::from_secs(300);
    let mut calm = 0;
    while calm < 30 && Instant::now() < deadline {
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(gpu, game, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0
            || !out.meshes.is_empty()
            || crate::voxel_grid::busy();
        calm = if busy { 0 } else { calm + 1 };
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// 露天的空格：天光满且不在液体里。
fn open(game: &VoxelGame, p: Vec3) -> bool {
    let cell = p.floor().as_ivec3().to_array();
    game.light_at(cell.into()).is_some_and(|l| l.sky == 15) && game.liquid_top(cell).is_none()
}

/// 脚下第一层不露天的格子上面。
fn ground(game: &VoxelGame, x: f32, z: f32) -> f32 {
    let mut y = 150.;
    while y > 2. && open(game, Vec3::new(x, y - 1., z)) {
        y -= 1.;
    }
    y
}

#[derive(Clone, Copy)]
struct Path3 {
    name: &'static str,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    /// 每帧平移。
    step: Vec3,
    /// 每帧转角和俯仰变化，度。
    turn: f32,
    nod: f32,
    /// 垂直视角。收窄一些时贴图格子在画面上更大，接近高分辨率下看到的样子。
    fov: f32,
}

impl Path3 {
    fn frame(&self, i: u32) -> Frame<'static> {
        let t = i as f32;
        let look = mw_player::Look {
            yaw: (self.yaw + self.turn * t).to_radians(),
            pitch: (self.pitch + self.nod * t).clamp(-80., 60.).to_radians(),
        };
        Frame {
            eye: (self.eye + self.step * t).as_dvec3(),
            forward: look.direction(),
            up: Vec3::Y,
            seconds: t / 60.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: self.fov,
            far: RADIUS as f32 * 16. * 1.5,
        }
    }

    fn pick(dice: &mut Dice, stand: Vec3, facing: f32, built: bool) -> Self {
        let name = dice.pick(&["still", "walk", "walk", "strafe", "turn", "whip"]);
        let yaw = facing
            + if built {
                dice.range(-30., 30.)
            } else {
                dice.range(-180., 180.)
            };
        let ahead = mw_player::Look {
            yaw: yaw.to_radians(),
            pitch: 0.,
        }
        .direction();
        let side = ahead.cross(Vec3::Y).normalize();
        let pace = dice.range(0.03, 0.12);
        let (step, turn, nod) = match name {
            "walk" => (ahead * pace, dice.range(-0.4, 0.4), 0.),
            "strafe" => (
                side * pace * if dice.next() < 0.5 { 1. } else { -1. },
                0.,
                0.,
            ),
            "turn" => (
                ahead * pace * 0.4,
                dice.range(-1.5, 1.5),
                dice.range(-0.4, 0.4),
            ),
            "whip" => (Vec3::ZERO, dice.pick(&[-1., 1.]) * dice.range(3., 7.), 0.),
            _ => (Vec3::ZERO, 0., 0.),
        };
        let high = if !built && dice.next() < 0.2 {
            dice.range(4., 25.)
        } else {
            0.
        };
        Path3 {
            name,
            eye: stand + Vec3::Y * (1.62 + high),
            yaw,
            pitch: dice.range(-28., 12.) - high,
            step,
            turn,
            nod,
            fov: if dice.next() < 0.5 {
                70.
            } else {
                dice.range(32., 70.)
            },
        }
    }
}

fn stage(game: &mut VoxelGame, gpu: &mut Renderer, kind: &str) {
    match kind {
        "yard" => yard::build(game),
        "blocks" => yard::gallery(game),
        "glass" => yard::glass(game),
        "surfaces" => yard::surfaces(game),
        "machines" => machines::build(game),
        "lights" => demos::demo_lights(game),
        "water" => demos::demo_tank(game, gpu),
        _ => {}
    }
}

pub fn run(out: &Path, tier: Tier) -> Result<(), String> {
    let number = |k: &str, d: u64| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let seed = number("MW_SEED", 1);
    let spots = number("MW_DATASET_SPOTS", 4);
    let frames = number("MW_STEPS", 24) as u32;
    let size = std::env::var("MW_SIZE").unwrap_or_else(|_| "640x360".into());
    let display = size
        .split_once('x')
        .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
        .ok_or("MW_SIZE 的格式应为 宽x高")?;
    let mut dice = Dice(seed);
    let mut gpu = Renderer::offscreen(display, false)?;
    gpu.set_glow(true)?;
    let (models, _) = crate::voxel_pack::models();
    let cfg = StreamConfig {
        radius_h: RADIUS,
        radius_v: 5,
        lod: vec![],
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&models, None, seed as i64, cfg)?;
    game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    game.set_ground_cover(crate::voxel_app::cover_from_env());
    game.set_manual_autosave(true);
    game.set_time_frozen(true);
    game.allow_flight(true);
    game.set_flying(true);
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, RADIUS);
    for spot in 0..spots {
        // 多数处要落在陆地上，水面只留少量。
        let water_ok = dice.next() < 0.2;
        let (mut x, mut z) = (0., 0.);
        for _ in 0..6 {
            x = dice.range(-1500., 1500.).floor() + 0.5;
            z = dice.range(-1500., 1500.).floor() + 0.5;
            game.teleport(Vec3::new(x, 90., z));
            game.set_flying(true);
            load(&mut game, &mut gpu);
            let feet = Vec3::new(x, ground(&game, x, z) - 1., z);
            let cell = feet.floor().as_ivec3().to_array();
            if water_ok || game.liquid_top(cell).is_none() {
                break;
            }
        }
        let kind = dice.pick(&STAGES);
        let built = kind != "land";
        let stand = Vec3::new(x, ground(&game, x, z), z);
        game.teleport(stand);
        game.set_flying(true);
        let facing = dice.range(-180., 180.);
        game.player_mut().look.yaw = facing.to_radians();
        load(&mut game, &mut gpu);
        if built {
            stage(&mut game, &mut gpu, kind);
            load(&mut game, &mut gpu);
        }
        let hours = match dice.next() {
            n if n < 0.45 => dice.range(8., 16.),
            n if n < 0.7 => dice.pick(&[5.5, 17.]) + dice.range(0., 2.),
            _ => dice.range(20., 28.) % 24.,
        };
        let weather = dice.pick(&["clear", "clear", "clear", "rain", "rain", "thunder"]);
        game.set_time_hours(hours);
        game.set_weather(weather)?;
        // 穿墙或钻地的机位换一条。
        let mut path = Path3::pick(&mut dice, stand, facing, built);
        for _ in 0..24 {
            // 镜头和前方一小段都要露天，免得整屏贴着一面墙。
            if (0..frames).all(|i| {
                let f = path.frame(i);
                open(&game, f.eye.as_vec3()) && open(&game, f.eye.as_vec3() + f.forward * 2.)
            }) {
                break;
            }
            path = Path3::pick(&mut dice, stand, facing, built);
        }
        let weather_view = RefCell::new(view::WeatherView::default());
        for _ in 0..8 {
            weather_view
                .borrow_mut()
                .update(&mut gpu, &game, path.eye, 0.);
        }
        view::set_submerged(&mut gpu, &game, path.eye);
        crate::top_effects::reset(&mut gpu);
        crate::top_effects::ready(&mut gpu, &game);
        crate::moving::Moving::default().draw(&mut gpu, &mut game, &[], &path.frame(0));
        eprintln!("第 {spot} 处 {kind} {weather} {hours:.1} 时，{}", path.name);
        let clip = WorldClip {
            scene: kind,
            path: path.name,
            seed: seed * 100 + spot,
            settings: Settings {
                display,
                frames,
                grid: 2,
            },
        };
        export_world(
            &mut gpu,
            out,
            clip,
            |i| path.frame(i),
            |gpu, _| {
                weather_view.borrow_mut().update(gpu, &game, path.eye, 0.);
                Ok(())
            },
        )?;
    }
    Ok(())
}
