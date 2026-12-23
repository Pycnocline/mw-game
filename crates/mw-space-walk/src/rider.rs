//! 跟着哪个空间，以及换空间。
use crate::convert::{between, camera, d3, f3, p3, OUTSIDE};
use crate::ground::{distance, landing, outside_landing};
use crate::habitat_constraint::{HabitatContact, SurfaceConstraint};
use crate::push::{push, Home};
use crate::view::SpaceView;
use glam::Vec3;
use mw_motion::Quat;
use mw_player::{collide::any_solid, Carried, Player, VoxelView};
use mw_space::{choose, Candidate, Grid, Hold, Placed, Settle};
use mw_space_store::{Space, SpaceKey};
use mw_world::BlockRegistry;

/// 换空间时最多往上让多少，格。
const LIFT: f32 = 1.2;

/// 附近的一个空间，姿态是这一刻的。
#[derive(Clone, Copy)]
pub struct Nearby<'a> {
    /// 编号。
    pub key: SpaceKey,
    /// 方块。
    pub space: &'a Space,
    /// 形状和姿态。
    pub placed: Placed,
    /// 怎样留住人。
    pub hold: Hold,
    /// 重叠时大的优先。
    pub priority: i32,
}

impl Nearby<'_> {
    /// 这个空间里的重力方向，按格子三个轴给出。大环无恒定假重力，返回 [`Vec3::ZERO`]；
    /// 真实受力由 `mw-physics` 按位置、速度、转速与角加速度结算。其余空间朝外层正下方。
    #[must_use]
    pub fn down(&self) -> Vec3 {
        match self.placed.grid {
            Grid::Ring(_) => Vec3::ZERO,
            Grid::Straight => f3(self.placed.pose.way_in([0.0, -1.0, 0.0])),
        }
    }

    /// 玩家看到的视图。
    #[must_use]
    pub fn view<'a, R: BlockRegistry>(&'a self, registry: &'a R) -> SpaceView<'a, R> {
        SpaceView::new(self.space, registry, self.placed.grid, self.down())
    }
}

/// 这一帧发生了什么。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// 换了空间。
    pub switched: bool,
    /// 被方块夹住，推不出来。
    pub crushed: bool,
}

/// 一个玩家与附着空间的关系。
#[derive(Clone, Debug)]
pub struct Rider {
    pub(crate) current: Option<SpaceKey>,
    /// 所在空间最近一次的样子。空间忽然消失时靠它回到外层。
    pub(crate) here: Placed,
    settle: Settle,
    /// 上一帧脚底在外层世界的位置，用来找落到了哪块甲板上。
    pub(crate) last: Option<[f64; 3]>,
    pub(crate) constraint: Option<SurfaceConstraint>,
    pub(crate) contact: HabitatContact,
    pub(crate) external_gravity: [f64; 3],
    pub(crate) substep_accum: f32,
}

impl Default for Rider {
    fn default() -> Self {
        Self {
            current: None,
            here: OUTSIDE,
            settle: Settle::DONE,
            last: None,
            constraint: None,
            contact: HabitatContact::default(),
            external_gravity: [0.0; 3],
            substep_accum: 0.0,
        }
    }
}

impl Rider {
    /// 读档或联机校正时直接指定所在的空间。玩家坐标应已是那个空间的格子坐标。
    #[must_use]
    pub fn inside(key: SpaceKey, placed: Placed) -> Self {
        Self {
            current: Some(key),
            here: placed,
            ..Self::default()
        }
    }

    /// 所在的空间，`None` 是主世界。
    #[must_use]
    pub fn current(&self) -> Option<SpaceKey> {
        self.current
    }

    /// 脚底在外层世界的位置。
    #[must_use]
    pub fn outer_feet(&self, player: &Player) -> [f64; 3] {
        self.here.point_out(player.body.pos.to_array())
    }

    /// 外层世界里的眼睛位置和镜头转动，画面用。
    #[must_use]
    pub fn camera(&self, player: &Player) -> ([f64; 3], Quat) {
        let eye = self.here.point_out(player.camera().eye.to_array());
        (eye, camera(player, &self.here, self.settle.turn()))
    }

    /// 玩家换成外层世界的坐标，供不认识附着空间的部分使用（区块流、拾取、音效、界面）。
    ///
    /// 眼睛的位置是准的；上下颠倒时脚底仍算在眼睛正下方。视角取最接近的朝向，不含歪斜，
    /// 画面请用 [`Self::camera`]。
    #[must_use]
    pub fn outer(&self, player: &Player) -> Carried {
        between(player, &self.here, &OUTSIDE, self.settle.turn()).0
    }

    /// 把外层世界的一个方向或速度差换到玩家脚下格子的三个轴上，例如击退。
    #[must_use]
    pub fn turn_in(&self, player: &Player, way: Vec3) -> Vec3 {
        let turn = self.here.turn_at(player.body.pos.to_array());
        f3(turn.inverse().apply(d3(way)))
    }

    /// 传送以后调用：不把传送前后的两点当成一次下落。
    pub fn forget_path(&mut self) {
        self.last = None;
    }

    /// 走完这一帧以后调用。`nearby` 应包含所在的空间；不在里面就当它已经消失。
    pub fn update<R: BlockRegistry>(
        &mut self,
        player: &mut Player,
        nearby: &[Nearby<'_>],
        outside: &dyn VoxelView,
        registry: &R,
        dt: f32,
    ) -> Outcome {
        self.settle.advance(f64::from(dt));
        let here = nearby.iter().find(|n| Some(n.key) == self.current);
        if let Some(n) = here {
            self.here = n.placed;
        }
        let mut out = Outcome::default();
        let landing = landing(self, player, nearby, registry);
        let grounded = player.body.on_ground;
        let list: Vec<Candidate<SpaceKey>> = nearby
            .iter()
            .map(|n| Candidate {
                id: n.key,
                distance: distance(self, player, n, registry),
                hold: n.hold,
                priority: n.priority,
                touched: landing.is_some_and(|(key, _)| key == n.key),
            })
            .collect();
        let ashore = outside_landing(self, player, outside).filter(|_| landing.is_none());
        let next = match ashore {
            Some(_) => None,
            None => choose(self.current, grounded, &list),
        };
        if next != self.current {
            let to = nearby.iter().find(|n| Some(n.key) == next);
            let feet = landing.filter(|(key, _)| Some(*key) == next).map(|l| l.1);
            let feet = feet.or(ashore);
            out.switched = self.switch(player, to, feet, outside, registry, here.is_none());
        }
        self.unwind(player);
        out.crushed = self.shove(player, nearby, outside, registry);
        self.last = Some(self.outer_feet(player));
        out
    }

    fn switch<R: BlockRegistry>(
        &mut self,
        player: &mut Player,
        to: Option<&Nearby<'_>>,
        feet: Option<[f64; 3]>,
        outside: &dyn VoxelView,
        registry: &R,
        must: bool,
    ) -> bool {
        let placed = to.map_or(OUTSIDE, |n| n.placed);
        let (mut carried, view) = between(player, &self.here, &placed, self.settle.turn());
        if let Some(feet) = feet {
            let moved = p3(feet) - carried.pos;
            carried.pos += moved;
            carried.previous += moved;
        }
        let inside = to.map(|n| n.view(registry));
        let around: &dyn VoxelView = match &inside {
            Some(v) => v,
            None => outside,
        };
        let mut body = player.body.clone();
        body.pos = carried.pos;
        let mut lift = 0.0;
        while any_solid(around, &body.aabb(&player.cfg)) {
            lift += 0.05;
            if lift > LIFT {
                // 那边没有容身之处就先不换。原来的空间已经没了时只能照换，由宿主处理。
                if must {
                    break;
                }
                return false;
            }
            body.pos.y = carried.pos.y + f64::from(lift);
        }
        if lift <= LIFT {
            carried.pos.y += f64::from(lift);
            carried.previous.y += f64::from(lift);
        }
        player.carry(carried);
        self.current = to.map(|n| n.key);
        self.here = placed;
        self.settle = view.settle;
        self.substep_accum = 0.0;
        self.contact = HabitatContact {
            in_volume: to.is_some_and(|n| matches!(n.placed.grid, Grid::Ring(_))),
            ..HabitatContact::default()
        };
        if feet.is_none() && to.is_some_and(|n| matches!(n.placed.grid, Grid::Ring(_))) {
            // 进入居住舱体积绝不自动授予站立。
            player.body.on_ground = false;
            player.body.contact = None;
        }
        true
    }

    /// 绕过整圈以后把坐标收回来，免得越走越大、精度变差。
    fn unwind(&self, player: &mut Player) {
        let at = player.body.pos.to_array();
        let home = self.here.grid.unwind(at);
        if home != at {
            let by = p3(home) - player.body.pos;
            player.carry(Carried {
                pos: player.body.pos + by,
                previous: player.previous() + by,
                vel: player.body.vel,
                look: player.look,
            });
        }
    }

    fn shove<R: BlockRegistry>(
        &self,
        player: &mut Player,
        nearby: &[Nearby<'_>],
        outside: &dyn VoxelView,
        registry: &R,
    ) -> bool {
        let own = nearby.iter().find(|n| Some(n.key) == self.current);
        let own = own.map(|n| n.view(registry));
        let home = Home {
            view: own.as_ref().map_or(outside, |v| v),
            placed: self.here,
        };
        let mut crushed = false;
        for n in nearby.iter().filter(|n| Some(n.key) != self.current) {
            let view = n.view(registry);
            let other = Home {
                view: &view,
                placed: n.placed,
            };
            crushed |= push(player, &home, &other);
        }
        if self.current.is_some() {
            let world = Home {
                view: outside,
                placed: OUTSIDE,
            };
            crushed |= push(player, &home, &world);
        }
        crushed
    }
}
