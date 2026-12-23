//! 所有载具和它们附近的地形。
use crate::cell::{Cell, Cell3};
use crate::craft::{Craft, CraftId, Memory, Status};
use crate::damage::Strain;
use crate::deck::{DeckContactReport, RingDeck};
use crate::drive::Controls;
use crate::grid::Grid;
use crate::sampling::CraftMotion;
use crate::terrain::Terrain;
use crate::tune::Tune;
use crate::wheel::Wheel;
use mw_motion::{Pose, Quat};
use mw_physics::UniformGravity;
use rapier3d::prelude as rp;
use rapier3d::prelude::{ColliderHandle, Vector};
use std::collections::{BTreeMap, HashMap};

/// 一步里发生的、宿主要处理的事。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// 载具的一格掉下来了，已从格子里拿掉：撞碎的，或断开后没有实心方块可依附的车轮、螺旋桨。
    CellBroken {
        /// 哪辆。
        craft: CraftId,
        /// 哪一格。
        cell: Cell3,
        /// 碎的是什么，用来决定掉落。
        was: Cell,
        /// 碎的地方，外面的坐标。
        at: [f32; 3],
    },
    /// 地形的一格该碎了。宿主改完地形后调用 [`World::ground_changed`]。
    GroundBroken(Cell3),
    /// 载具断开，断下来的部分成了新的一辆，格子坐标不变。
    Split {
        /// 原来那辆。
        from: CraftId,
        /// 断下来的。
        into: CraftId,
    },
    /// 一格也不剩，或掉到 [`Tune::floor`] 以下，已移除。
    Gone(CraftId),
}

/// 一个物理世界。
pub struct World {
    /// 物理参数，可随时改。
    pub tune: Tune,
    pub(crate) dt: f32,
    pub(crate) now: u64,
    pub(crate) next: u32,
    pub(crate) crafts: BTreeMap<CraftId, Craft>,
    /// 只按句柄查，不遍历它来决定次序。
    pub(crate) owners: HashMap<ColliderHandle, CraftId>,
    /// 显式注入的统一重力场；`None` 时按 `tune.gravity` 沿 `-Y` 回退。
    pub(crate) gravity_field: Option<UniformGravity>,
    /// 当前物理步对应的游戏时刻（整数毫秒）。
    pub(crate) time_ms: u64,
    /// 各载具由实际物理步得到的运动采样（不含渲染插值）。
    pub(crate) motion: BTreeMap<CraftId, CraftMotion>,
    /// 本步参与内壁接触求解的旋转大环列表。
    pub(crate) ring_decks: Vec<RingDeck>,
    /// 最近一步的旋转内壁接触快照。
    pub(crate) deck_contacts: Vec<DeckContactReport>,
    pub(crate) terrain: Terrain,
    pub(crate) strain: Strain,
    pub(crate) pipeline: rp::PhysicsPipeline,
    pub(crate) islands: rp::IslandManager,
    pub(crate) broad: rp::DefaultBroadPhase,
    pub(crate) narrow: rp::NarrowPhase,
    pub(crate) bodies: rp::RigidBodySet,
    pub(crate) colliders: rp::ColliderSet,
    pub(crate) joints: rp::ImpulseJointSet,
    pub(crate) multi: rp::MultibodyJointSet,
    pub(crate) soft: rp::SoftBodySet,
    pub(crate) ccd: rp::CCDSolver,
}

impl World {
    /// 新世界。`dt` 是固定步长，建议 1/60 秒。
    #[must_use]
    pub fn new(dt: f32, tune: Tune) -> Self {
        Self {
            tune,
            dt,
            now: 0,
            next: 1,
            crafts: BTreeMap::new(),
            owners: HashMap::new(),
            gravity_field: None,
            time_ms: 0,
            motion: BTreeMap::new(),
            ring_decks: Vec::new(),
            deck_contacts: Vec::new(),
            terrain: Terrain::default(),
            strain: Strain::new(),
            pipeline: rp::PhysicsPipeline::new(),
            islands: rp::IslandManager::new(),
            broad: rp::DefaultBroadPhase::new(),
            narrow: rp::NarrowPhase::new(),
            bodies: rp::RigidBodySet::new(),
            colliders: rp::ColliderSet::new(),
            joints: rp::ImpulseJointSet::new(),
            multi: rp::MultibodyJointSet::new(),
            soft: rp::SoftBodySet::new(),
            ccd: rp::CCDSolver::new(),
        }
    }

    /// 驾驶输入。一直有效，直到下次设置。
    pub fn control(&mut self, id: CraftId, controls: Controls) {
        let Some(c) = self.crafts.get_mut(&id) else {
            return;
        };
        let new = controls.clean();
        if new != c.controls {
            c.controls = new;
            self.bodies[c.body].wake_up(true);
        }
    }

    /// 电动机在哪几格，此刻各要出几成力（0 到 1）。停稳休眠的不用电。
    #[must_use]
    pub fn motors(&self, id: CraftId) -> (&[Cell3], f32) {
        let Some(c) = self.crafts.get(&id) else {
            return (&[], 0.0);
        };
        let rests = self.bodies[c.body].is_sleeping() && c.controls.idle();
        let effort = if rests {
            0.0
        } else {
            c.works.effort(&c.controls)
        };
        (&c.works.motors, effort)
    }

    /// 电动机分到的电，折合几台供足。一直有效，直到下次设置。
    pub fn energize(&mut self, id: CraftId, current: f32) {
        if let Some(c) = self.crafts.get_mut(&id) {
            c.current = if current.is_finite() { current } else { 0.0 };
        }
    }

    /// 电动机此刻分到的电，折合几台供足。
    #[must_use]
    pub fn current(&self, id: CraftId) -> f32 {
        self.crafts.get(&id).map_or(0.0, |c| c.current)
    }

    /// 存档时除了格子和姿态还要存的东西。
    #[must_use]
    pub fn memory(&self, id: CraftId) -> Option<Memory> {
        self.crafts.get(&id).map(Craft::memory)
    }

    /// 读档：把 [`World::memory`] 存下的东西放回去。格子要和存的时候一样。
    pub fn recall(&mut self, id: CraftId, memory: &Memory) {
        if let Some(c) = self.crafts.get_mut(&id) {
            c.recall(memory);
        }
    }

    /// 所有载具的编号，从小到大。
    pub fn ids(&self) -> impl Iterator<Item = CraftId> + '_ {
        self.crafts.keys().copied()
    }

    /// 载具的格子。
    #[must_use]
    pub fn grid(&self, id: CraftId) -> Option<&Grid> {
        self.crafts.get(&id).map(|c| &c.grid)
    }

    /// 车轮，画面用。
    #[must_use]
    pub fn wheels(&self, id: CraftId) -> &[Wheel] {
        self.crafts.get(&id).map_or(&[], |c| &c.wheels)
    }

    /// 仪表盘。
    #[must_use]
    pub fn status(&self, id: CraftId) -> Option<Status> {
        let c = self.crafts.get(&id)?;
        let g = self.effective_tune(wide(self.bodies[c.body].center_of_mass()));
        Some(c.status(self.bodies[c.body].is_sleeping(), &g))
    }

    /// 只含这一步新装或换过外形的碰撞体：求解器更新粗筛时跳过没变过的，所以要和原来那份一起查。
    pub(crate) fn query_broad(&self) -> rp::DefaultBroadPhase {
        let handles: Vec<_> = self.colliders.iter().map(|(h, _)| h).collect();
        let mut bp = rp::DefaultBroadPhase::new();
        let params = rp::IntegrationParameters {
            dt: self.dt,
            ..Default::default()
        };
        bp.update(
            &params,
            &self.colliders,
            &self.bodies,
            &handles,
            &[],
            &mut Vec::new(),
        );
        bp
    }

    /// 装入的地形块数，调试用。
    #[must_use]
    pub fn terrain_chunks(&self) -> usize {
        self.terrain.loaded()
    }

    pub(crate) fn pose_of(&self, c: &Craft) -> Pose {
        let b = &self.bodies[c.body];
        let (p, q) = (b.translation(), b.rotation());
        Pose {
            at: wide(p),
            turn: Quat([q.x, q.y, q.z, q.w].map(f64::from)),
            velocity: wide(b.linvel() + b.angvel().cross(p - b.center_of_mass())),
            spin: wide(b.angvel()),
        }
    }

    /// 姿态。原点是格子原点，速度也是原点处的速度。
    #[must_use]
    pub fn pose(&self, id: CraftId) -> Option<Pose> {
        self.crafts.get(&id).map(|c| self.pose_of(c))
    }

    /// 某格地形变了，下一步会重新读它。附近停着的载具会醒过来。
    pub fn ground_changed(&mut self, at: Cell3) {
        self.terrain.change(at);
        self.wake(at, 4.0);
    }

    /// 叫醒这一点附近停着的载具：水位变了、下面的机关动了时用。
    pub fn wake(&mut self, at: Cell3, radius: f32) {
        let p = Vector::new(at[0] as f32, at[1] as f32, at[2] as f32);
        for c in self.crafts.values() {
            let b = &mut self.bodies[c.body];
            if (b.center_of_mass() - p).length() < c.reach + radius {
                b.wake_up(true);
            }
        }
    }
}

pub(crate) fn vector(v: [f64; 3]) -> Vector {
    Vector::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

fn wide(v: Vector) -> [f64; 3] {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}
