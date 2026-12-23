//! 自己开的那辆在本机先走：同一套物理、同样的按键，不等服务端来回。
//!
//! 每一步的按键都带着步号报给服务端，服务端在同一步换操作，所以两边算出来的路几乎一样。
//! 服务端隔一阵说它走完某一步时在哪，和本机那一步比：对不上就从那里按同样的按键重走一遍，画面再慢慢挪过去。
//! 撞坏、断开和掉落只听服务端的，这里不算。
mod clock;
mod ghost;
mod mates;
mod post;

use crate::catalog::Catalog;
use crate::fleet::{Fleet, RATE};
use crate::ground::{loaded, Land};
use crate::helm::coarse;
use clock::Clock;
use ghost::{Gap, Ghost};
use mw_motion::Pose;
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::{Controls, Tune, World as Physics};
use mw_world::{BlockAccess, BlockPos};
use std::collections::{BTreeMap, VecDeque};

/// 刚坐上去时猜服务端已经走到多少步以后。
const GUESS: f64 = 8.0;
/// 记多少步的按键。
const KEEP: usize = 240;
/// 一次最多补多少步，画面卡住再久也不多补。
const CATCH_UP: u64 = 30;
/// 三秒里从头重走这么多次，就是本机算不准，先照服务端的摆。
const STRIKES: usize = 6;
/// 每这么多格，两次重走之间多隔一步。
const DEAR: u64 = 400;
/// 算不准时歇多少步。
const REST: u64 = 240;
/// 下车后最多再走多少步，等车停稳。
const LINGER: u64 = 300;

/// 一帧里要用到的东西。
pub struct Scene<'a, W: ?Sized> {
    /// 摆着镜像的车队。
    pub fleet: &'a mut Fleet,
    /// 载具的方块。
    pub spaces: &'a Spaces,
    /// 方块在物理里的样子。
    pub catalog: &'a Catalog,
    /// 本机手里的地形。
    pub world: &'a W,
}

/// 服务端最近给的一辆的位置。
pub(crate) struct Fix {
    pub key: SpaceKey,
    pub revision: u64,
    pub step: u64,
    pub pose: Pose,
}

struct Moment {
    step: u64,
    offset: f64,
    controls: Controls,
}

pub(crate) struct Lead {
    pub key: SpaceKey,
    physics: Physics,
    clock: Clock,
    /// 每一步的按键，步号从小到大。
    past: VecDeque<Moment>,
    heard: u64,
    controls: Controls,
    /// 下车时是第几步；还坐着时没有。
    left: Option<u64>,
    own: Option<Ghost>,
    mates: BTreeMap<SpaceKey, Ghost>,
    truth: Option<(u64, Pose)>,
    share: f32,
    strikes: VecDeque<u64>,
    /// 上次重走时在第几步。
    redone: u64,
    /// 到这一步之前不自己算。
    rest: u64,
}

impl Lead {
    pub fn new(key: SpaceKey, tune: Tune, step: u64) -> Self {
        let tune = Tune {
            break_craft: false,
            break_ground: false,
            ..tune
        };
        Self {
            key,
            physics: Physics::new(1.0 / RATE as f32, tune),
            clock: Clock::new(step as f64 + GUESS),
            past: VecDeque::new(),
            heard: 0,
            controls: Controls::default(),
            left: None,
            own: None,
            mates: BTreeMap::new(),
            truth: None,
            share: 1.0,
            strikes: VecDeque::new(),
            redone: 0,
            rest: 0,
        }
    }

    /// 这一帧的按键；下了车为 `None`，等于拉手刹。
    pub fn hold(&mut self, controls: Option<Controls>) {
        let now = self.last();
        self.left = match controls {
            Some(_) => None,
            None => self.left.or(Some(now)),
        };
        self.controls = coarse(controls.unwrap_or_default());
    }

    /// 走到第几步了。
    fn last(&self) -> u64 {
        self.past.back().map_or(0, |m| m.step)
    }

    /// 服务端走完第 `step` 步时在哪，下一帧对。
    pub fn trust(&mut self, step: u64, pose: Pose) {
        if self.truth.is_none_or(|(s, _)| s < step) {
            self.truth = Some((step, pose));
        }
    }

    pub fn ground_changed(&mut self, at: BlockPos) {
        self.physics.ground_changed([at.x, at.y, at.z]);
    }

    /// 本机算出来的位置；暂时没在算时没有。
    pub fn view(&self) -> Option<Pose> {
        let k = self.clock.now() - self.last() as f64;
        self.own.as_ref()?.between(k)
    }

    /// 车停稳了，或下车太久，不用再算。
    pub fn over(&self) -> bool {
        self.left.is_some_and(|at| {
            let still = self.own.as_ref().is_none_or(|g| {
                let status = self.physics.status(g.id);
                status.is_none_or(|s| s.asleep)
            });
            still || self.last() > at + LINGER
        })
    }

    /// 先和服务端对，再走完 `dt` 秒。返回对之前和对之后的位置，画面要抹平的就是这点差。
    pub fn advance<W: BlockAccess + ?Sized>(
        &mut self,
        scene: &Scene<'_, W>,
        fixes: &[Fix],
        dt: f64,
    ) -> Option<(Pose, Pose)> {
        let was = self.view();
        self.fit(scene, fixes);
        self.meet(scene, fixes);
        self.settle(scene, fixes);
        let shift = was.zip(self.view());
        let still = self.own.as_ref().is_none_or(|g| {
            let pose = g.pose(&self.physics);
            pose.is_none_or(|p| crate::slip::length(p.velocity) < 0.2)
        });
        let c = &self.controls;
        let free = still && c.throttle == 0.0 && c.lift == 0.0 && c.steer == 0.0;
        self.clock.tick(dt * RATE as f64, free);
        let target = self.clock.now().max(0.0) as u64;
        let first = (self.last() + 1).max(target.saturating_sub(CATCH_UP));
        for step in first..=target {
            self.past.push_back(Moment {
                step,
                offset: self.clock.offset,
                controls: self.controls,
            });
            self.step(scene, step, self.controls);
        }
        while self.past.len() > KEEP {
            self.past.pop_front();
        }
        shift
    }

    fn step<W: BlockAccess + ?Sized>(&mut self, scene: &Scene<'_, W>, step: u64, c: Controls) {
        let Some(own) = &mut self.own else { return };
        let motors = self.physics.motors(own.id).0.len();
        self.physics.energize(own.id, self.share * motors as f32);
        self.physics.control(own.id, c);
        self.physics.set_time_ms(step * 1000 / RATE);
        self.physics.step(&Land {
            world: scene.world,
            catalog: scene.catalog,
        });
        own.note(&self.physics, step);
        for ghost in self.mates.values_mut() {
            ghost.note(&self.physics, step);
        }
    }

    /// 方块改过的，物理跟着改；周围地形没到齐就先不算。
    fn fit<W: BlockAccess + ?Sized>(&mut self, scene: &Scene<'_, W>, fixes: &[Fix]) {
        let Some(own) = &mut self.own else { return };
        let revision = fixes.iter().find(|f| f.key == self.key).map(|f| f.revision);
        let ready = match (revision, scene.spaces.get(self.key)) {
            (Some(r), Some(space)) => {
                r == own.revision || own.refit(&mut self.physics, scene.catalog, space, r)
            }
            _ => false,
        };
        let around = own.pose(&self.physics).zip(scene.fleet.bounds(self.key));
        if !ready || around.is_none_or(|(pose, b)| !loaded(scene.world, &pose, b)) {
            self.drop_own();
        }
    }

    fn drop_own(&mut self) {
        if let Some(g) = self.own.take() {
            self.physics.remove(g.id);
        }
    }

    /// 和服务端在同一步的位置比，对不上就从那一步重走。
    fn settle<W: BlockAccess + ?Sized>(&mut self, scene: &Scene<'_, W>, fixes: &[Fix]) {
        let Some((step, truth)) = self.truth else {
            return;
        };
        if let Some(own) = &self.own {
            // 早就忘了的一步比不了，等下一份。
            if step < self.past.front().map_or(0, |m| m.step) {
                return;
            }
            let mine = own.gap(step, &truth).unwrap_or(Gap::Far);
            if mine.max(self.mates_off(fixes)) == Gap::Close {
                return;
            }
            // 大车重走一遍很贵，隔久一点才改一次。
            if self.last() < self.redone + own.cells(&self.physics) / DEAR {
                return;
            }
            if mine == Gap::Far && self.gives_up(step) {
                return;
            }
        }
        self.replay(scene, fixes, step, &truth);
    }

    /// 三秒里远得离谱的次数太多就歇一阵，照服务端的摆。
    fn gives_up(&mut self, step: u64) -> bool {
        self.strikes.push_back(step);
        while self.strikes.front().is_some_and(|s| s + 180 < step) {
            self.strikes.pop_front();
        }
        let hopeless = self.strikes.len() > STRIKES;
        if hopeless {
            self.strikes.clear();
            self.rest = self.last() + REST;
            self.drop_own();
        }
        hopeless
    }

    /// 从服务端的位置起，把之后的按键重走一遍。
    fn replay<W: BlockAccess + ?Sized>(
        &mut self,
        scene: &Scene<'_, W>,
        fixes: &[Fix],
        step: u64,
        truth: &Pose,
    ) {
        if self.last() < self.rest {
            return;
        }
        if self.own.is_none() {
            let berth = scene.fleet.berths.get(&self.key);
            let (Some(b), Some(space)) = (berth, scene.spaces.get(self.key)) else {
                return;
            };
            if !loaded(scene.world, truth, b.bounds) {
                return;
            }
            // 修订号留到下一帧由 `fit` 核对。
            let as_is = (b.heading, u64::MAX);
            self.own = Ghost::build(&mut self.physics, scene.catalog, space, as_is, truth);
        }
        let Some(own) = &mut self.own else { return };
        own.rewind(&mut self.physics, step, truth);
        self.rewind_mates(fixes, step);
        self.redone = self.last();
        let after = self.past.iter().filter(|m| m.step > step);
        let turns: Vec<_> = after.map(|m| (m.step, m.controls)).collect();
        for (step, controls) in turns {
            self.step(scene, step, controls);
        }
    }
}
