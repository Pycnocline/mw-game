//! `MW_FORGE=秒数[,每秒张数]`：在出生点旁搭一座熔星炉，拍全貌、人在环上、站在环上看炉心，
//! 再从楼梯塔顶走上环往前走这么多秒，用玩家自己的镜头连拍，可以合成录像。
//!
//! 加上 `MW_FAR=160,600,1500` 改成走到这么远的地方看它，见 `afar`。
//!
//! `MW_FORGE=behind`：站上环跟着转，在底部、侧面和顶部各用第三人称拍背面和正面。
//!
//! 炉心按点着来画，不用真的喂燃料。

mod behind;

use super::ring::Reel;
use super::{view, SIZE};
use glam::{Vec2, Vec3};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::{FrameInput, MoveInput};
use mw_scene::voxel::energy;
use mw_scene::voxel::figure::Person;
use mw_stream::{LodRing, StreamConfig};
use mw_world::{BlockPos, BlockRegistry};
use std::path::Path;
use std::time::Duration;

const FPS: u32 = 60;
/// 等区块、搭建和网格最多多少帧。
const PATIENCE: u32 = 60_000;
/// 炉心离控制器多远，与蓝图一致。
const CORE: [i32; 3] = [0, 111, -50];

struct Stage {
    game: VoxelGame,
    gpu: Renderer,
    reel: Reel,
    /// 炉心正中。
    core: Vec3,
}

pub fn run(path: &Path, scene: &str, compat: bool, tier: Tier, time: f32) -> Result<(), String> {
    let mut words = scene.split(',').map(str::trim);
    let mut number = |or: u32| words.next().and_then(|w| w.parse().ok()).unwrap_or(or);
    let (seconds, rate) = (number(6), number(1).clamp(1, FPS));
    let mut gpu = Renderer::offscreen(SIZE, compat)?;
    gpu.set_glow(std::env::var_os("MW_GLOW").is_some())?;
    gpu.time_of_day = time;
    let cfg = StreamConfig {
        radius_h: 18,
        radius_v: 14,
        lod: vec![LodRing { from: 16, step: 2 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut game = VoxelGame::open_with(&models, None, 2026, cfg)?;
    for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    view::fit_fog(&mut gpu, 18);
    super::settle(&mut game, &mut gpu);

    let feet = game.player().body.pos.floor().as_ivec3();
    let at = BlockPos::new(feet.x, feet.y + 1, feet.z - 8);
    let id = game.registry().lookup("base:star_forge_core_controller");
    game.set_block(at, id.ok_or("没有熔星炉的方块")?);
    let core = at.offset(CORE);
    let mut stage = Stage {
        game,
        gpu,
        reel: Reel::new(path),
        core: Vec3::new(core.x as f32, core.y as f32, core.z as f32) + 0.5,
    };
    stage.build(at)?;
    if let Some(far) = std::env::var_os("MW_FAR") {
        let far = far.to_string_lossy();
        let Stage {
            game,
            gpu,
            reel,
            core,
        } = &mut stage;
        return super::afar::run(game, gpu, reel, *core, &far);
    }
    if scene.trim() == "behind" {
        return stage.portraits();
    }
    stage.pictures()?;
    stage.walk(seconds, rate)
}

impl Stage {
    fn step(&mut self, input: &FrameInput) -> bool {
        self.reel.step(&mut self.game, &mut self.gpu, input)
    }

    fn wait(&mut self, what: &str, done: impl Fn(&mut VoxelGame) -> bool) -> Result<(), String> {
        for _ in 0..PATIENCE {
            if done(&mut self.game) {
                return Ok(());
            }
            self.step(&FrameInput::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        Err(format!("等不到：{what}"))
    }

    fn build(&mut self, at: BlockPos) -> Result<(), String> {
        let top = [-85, 85].map(|d| at.offset([d, 195, -50 + d]));
        self.wait("周围区块", |g| {
            top.iter().all(|&p| g.block(p).is_some())
        })?;
        // 控制器放下后的下一帧才查得到搭建清单。
        self.step(&FrameInput::default());
        let cells = self.game.megabuild_start(at);
        if cells == 0 {
            return Err("控制器没有搭建清单".into());
        }
        eprintln!("要搭 {cells} 格");
        self.wait("搭完", |g| {
            g.megabuild_tick();
            g.megabuild_remaining() == 0
        })?;
        self.wait("成形", |g| g.ring_landing().is_some())?;
        let mut built = false;
        for _ in 0..PATIENCE {
            built |= self.step(&FrameInput::default());
            if built {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        // 网格分许多帧送完。
        for _ in 0..FPS * 6 {
            self.step(&FrameInput::default());
            std::thread::sleep(Duration::from_millis(2));
        }
        self.light();
        Ok(())
    }

    fn light(&mut self) {
        let core = self.core.floor().as_ivec3().to_array();
        if let Some((voxels, _)) = self.gpu.voxels() {
            voxels.set_energy(&energy::star_forge(core.map(i64::from)));
        }
    }

    /// 从 `from` 看 `to`，都从炉心量起。
    fn look(
        &mut self,
        from: Vec3,
        to: Vec3,
        up: Vec3,
        people: &[(Vec3, f32)],
    ) -> Result<(), String> {
        self.light();
        let core = self.core;
        let standing = crate::moving::People {
            holding: Default::default(),
            seen: people
                .iter()
                .enumerate()
                .map(|(i, &(feet, yaw))| Person::standing(i as u64, core + feet, yaw))
                .collect(),
            unseen: None,
        };
        let mut cast = crate::moving::Cast::default();
        cast.show(&mut self.gpu, &self.game, &standing, 0., Vec::new());
        let way = (to - from).normalize();
        let view = [core + from, way, up];
        self.reel.shoot(&mut self.game, &mut self.gpu, view, &[])
    }

    fn pictures(&mut self) -> Result<(), String> {
        // 环内侧最低处的地面在炉心下方 70.4 格。
        let deck = -70.4;
        let people = [
            (Vec3::new(3.0, deck + 0.1, 1.0), 1.2),
            (Vec3::new(-6.0, deck + 0.3, -2.0), -1.0),
            (Vec3::new(-2.0, deck + 0.4, 15.5), 0.0),
            (Vec3::new(-9.0, deck + 0.6, 10.0), 2.2),
        ];
        let up = Vec3::Y;
        self.look(
            Vec3::new(62.0, -84.0, 138.0),
            Vec3::new(0., -10., 0.),
            up,
            &people,
        )?;
        self.look(
            Vec3::new(34.0, -52.0, 44.0),
            Vec3::new(-4., deck + 2.0, 6.),
            up,
            &people,
        )?;
        self.look(
            Vec3::new(20.0, deck + 5.5, 21.0),
            Vec3::new(-6., deck + 5.0, 2.),
            up,
            &people,
        )?;
        // 站在环的两侧，头朝炉心：看见炉心在头顶，环从两边翻上去。
        for angle in [-0.35f32, -0.95] {
            let inward = -Vec3::new(angle.cos(), angle.sin(), 0.0);
            let eye = inward * (deck + 1.7) + Vec3::Z * 9.0;
            let along = inward.cross(Vec3::Z);
            let to = eye + along * 0.35 + inward - Vec3::Z * 0.1;
            self.look(eye, to, inward, &people)?;
        }
        Ok(())
    }

    /// 沿水平方向走到离炉心轴线 `to` 的地方，每 `every` 帧拍一张。
    fn go(&mut self, to: Vec2, every: u32) -> Result<(), String> {
        for i in 0..600 {
            let p = self.game.player().body.pos.as_vec3() - self.core;
            let way = to - Vec2::new(p.x, p.z);
            if way.length() < 0.3 || self.game.on_space().is_some() {
                break;
            }
            self.game.player_mut().look.yaw = way.x.atan2(-way.y);
            self.advance(i, every, [1.0, 0.0])?;
        }
        Ok(())
    }

    fn advance(&mut self, i: u32, every: u32, [forward, right]: [f32; 2]) -> Result<(), String> {
        let ahead = FrameInput {
            movement: MoveInput {
                forward,
                right,
                ..MoveInput::default()
            },
            ..FrameInput::default()
        };
        if i.is_multiple_of(every) {
            self.light();
            self.reel.take(&mut self.game, &mut self.gpu, &ahead)
        } else {
            self.step(&ahead);
            Ok(())
        }
    }

    /// 从楼梯塔顶走上环。
    fn board(&mut self, every: u32) -> Result<(), String> {
        // 楼梯最后一段的起点，再上六级就是塔顶。
        self.game.teleport(self.core + Vec3::new(3.5, -72.5, 30.0));
        self.wait("站稳", |g| !g.teleporting() && g.player().body.on_ground)?;
        self.game.player_mut().look.pitch = 0.05;
        for to in [[3.5, 22.5], [1.0, 20.0], [0.0, 13.2], [0.0, 4.0]] {
            self.go(Vec2::from(to), every)?;
        }
        if self.game.on_space().is_none() {
            return Err("没有踏上环".into());
        }
        Ok(())
    }

    fn walk(&mut self, seconds: u32, rate: u32) -> Result<(), String> {
        let every = FPS / rate;
        self.board(every)?;
        // 踏上来时面朝步道；走到中线后慢慢转向前进方向，再抬头看炉心。
        let mut turned = 0.0;
        for i in 0..seconds * FPS {
            let across = self.game.on_space().map_or(0.0, |(_, p)| p.z);
            let look = &mut self.game.player_mut().look;
            if across < 14.0 && turned < std::f32::consts::FRAC_PI_2 {
                look.yaw += 0.02;
                turned += 0.02;
            }
            if turned > 1.5 && look.pitch < 0.62 {
                look.pitch += 0.003;
            }
            // 面前是护栏就先沿圆边走到没有护栏的一段。
            let bay = self
                .game
                .on_space()
                .map_or(0.0, |(_, p)| p.x.rem_euclid(32.0));
            let open = (20.0..29.0).contains(&bay) || across < 17.0;
            let way = if open { [1.0, 0.0] } else { [0.0, 1.0] };
            self.advance(i, every, way)?;
        }
        eprintln!("走了 {seconds} 秒，在环上：{:?}", self.game.on_space());
        Ok(())
    }
}
