//! 炸药爆炸的画面：把游戏给的爆炸事件和引信交给 [`mw_blastfx`]，再管掀飞的碎块和镜头震动。
//!
//! 只有最高档光影有；别的档照旧用通用粒子。只读世界，不写回游戏状态。

mod chips;

use chips::Chips;
use glam::{IVec3, Vec3};
use mw_blastfx::{Blast, BlastFx, Pile, Shared, Stage, ID};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::{Boom, FxEvent, VoxelGame};
use mw_scene::voxel::ChunkMesh;
use mw_ui::settings::Settings;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::cell::RefCell;

/// 炸药方块，没点着的和点着的。
const CHARGES: [&str; 2] = ["base:tnt", "base:tnt_lit"];
/// 同时最多看几根引信。
const FUSES: usize = 4;
/// 引信画出来有多长，毫秒。连锁里还要等很久的那些先不短。
const FUSE_MS: f32 = 4000.;
/// 估一堆炸药多大时，每个方向最多数这么多格。
const FAR: i32 = 64;
/// 离镜头这么远以外的爆炸不画，单位格。
const SEEN: f32 = 768.;

thread_local! {
    /// 装着的通道从这里取画面；装不上时是 `Err`，重建渲染器前不再试。
    static LINK: RefCell<Option<Result<Shared, ()>>> = const { RefCell::new(None) };
}

/// 重建渲染器或换世界后从头来。
pub fn reset(gpu: &mut Renderer) {
    gpu.remove_scene_effect(ID);
    LINK.set(None);
}

/// 每帧画之前调用：最高档装上，别的档撤掉。
pub fn sync(gpu: &mut Renderer) {
    let top = gpu.voxels().is_some_and(|(v, _)| v.tier() == Tier::Top);
    let had = LINK.with_borrow(Option::is_some);
    if top == had {
        return;
    }
    if !top {
        return reset(gpu);
    }
    let shared = Shared::default();
    let own = shared.clone();
    let made = gpu.set_scene_effect(ID, |device| Box::new(BlastFx::new(device, own)));
    LINK.set(Some(made.map(|()| shared).map_err(|why| {
        eprintln!("爆炸画面用不了：{why}");
    })));
}

fn link() -> Option<Shared> {
    LINK.with_borrow(|l| l.as_ref()?.as_ref().ok().cloned())
}

/// 一局里的爆炸画面。
#[derive(Default)]
pub struct BlastView {
    stage: Stage,
    chips: Chips,
    /// 这一帧由它画爆炸，通用粒子就不用再画。
    active: bool,
    /// 镜头离最近一次爆炸有多近，1 是就在跟前。
    felt: f32,
}

fn solid(game: &VoxelGame, p: IVec3) -> bool {
    let block = game.block(BlockPos::new(p.x, p.y, p.z));
    block.is_some_and(|b| game.registry().is_solid(b))
}

/// 是不是还没炸的炸药。
fn charge(game: &VoxelGame, p: IVec3) -> bool {
    let block: Option<BlockId> = game.block(BlockPos::new(p.x, p.y, p.z));
    let reg = game.registry();
    block.is_some() && CHARGES.iter().any(|name| reg.lookup(name) == block)
}

/// 从爆炸的地方往三个方向数还没炸的炸药，估出整堆在哪、有多少个。
fn pile(at: IVec3, charge: &dyn Fn(IVec3) -> bool) -> Pile {
    let one = |way: IVec3| {
        // 挨着的几格这一步已经炸没了。
        let from = (1..=3).find(|k| charge(at + way * *k)).unwrap_or(FAR);
        let last = (from..FAR).take_while(|k| charge(at + way * *k)).last();
        last.unwrap_or(0) as f32
    };
    let (mut middle, mut charges) = (at.as_vec3() + 0.5, 1.);
    for axis in [IVec3::X, IVec3::Y, IVec3::Z] {
        let (ahead, behind) = (one(axis), one(-axis));
        middle += axis.as_vec3() * (ahead - behind) * 0.5;
        charges *= 1. + ahead + behind;
    }
    Pile { middle, charges }
}

/// 一条事件里分开的几处。
fn spots(boom: &Boom) -> Vec<Blast> {
    let many = usize::from(boom.spots).min(boom.samples.len());
    let spots = if many == 0 {
        &[boom.at][..]
    } else {
        &boom.samples[..many]
    };
    let charges = boom.charges.max(1) as f32 / spots.len() as f32;
    spots
        .iter()
        .map(|at| Blast {
            at: Vec3::from(*at),
            charges,
        })
        .collect()
}

impl BlastView {
    /// 消费这一帧的爆炸事件，推进画面。`settings` 里关了粒子就不画。
    pub fn update(
        &mut self,
        game: &VoxelGame,
        events: &[FxEvent],
        settings: &Settings,
        [eye, forward]: [Vec3; 2],
        dt: f32,
    ) {
        let on = settings.particles != mw_ui::settings::ParticleDensity::Off;
        let Some(shared) = link().filter(|_| on) else {
            if std::mem::take(&mut self.active) {
                *self = Self::default();
                link().inspect(|s| s.put(Default::default()));
            }
            return;
        };
        self.active = true;
        let solid = |p| solid(game, p);
        for event in events {
            let FxEvent::Boom { boom } = event else {
                continue;
            };
            let away = eye.distance(Vec3::from(boom.at));
            if away > SEEN {
                continue;
            }
            let blasts = spots(boom);
            let whole = pile(blasts[0].at.floor().as_ivec3(), &|p| charge(game, p));
            let ground = |p| solid(p) && !charge(game, p);
            self.stage.explode(&blasts, whole, &ground);
            let carry = 40. + 14. * (boom.charges as f32).cbrt();
            self.felt = self.felt.max(1. - away / carry).clamp(0., 1.);
            self.chips.fling(game, &blasts, self.stage.cell());
        }
        self.felt *= (-0.8 * dt).exp();
        self.chips.step(dt, &solid);
        let fuses: Vec<(IVec3, f32)> = game
            .fuses(FUSES)
            .into_iter()
            .map(|(at, left)| (at, (1. - left as f32 / FUSE_MS).clamp(0., 1.) * 0.95))
            .collect();
        shared.put(self.stage.frame(dt, &fuses, forward, &solid));
    }

    /// 爆炸由这里画，通用粒子不用管。
    pub fn active(&self) -> bool {
        self.active
    }

    /// 掀飞的碎块，和掉落物一起交给渲染器。
    pub fn meshes(&self, game: &VoxelGame) -> Vec<ChunkMesh> {
        self.chips.meshes(game)
    }

    /// 爆炸把镜头震偏一点，给出震过的朝向。
    pub fn shake(&self, settings: &Settings, forward: Vec3, up: Vec3) -> Vec3 {
        if !settings.accessibility.blast_shake || !self.active {
            return forward;
        }
        let [right, rise] = self.stage.sway().map(|v| v * self.felt);
        let side = forward.cross(up).normalize_or_zero();
        let over = side.cross(forward);
        (forward + side * right + over * rise).normalize_or(forward)
    }
}

#[cfg(test)]
mod tests;
