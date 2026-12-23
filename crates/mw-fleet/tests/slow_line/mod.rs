//! 服务端的车和客户端手里的车，中间隔一条慢线路。
use crate::common::{Yard, CAR};
use mw_fleet::{
    Controls, Fleet, Heading, HelmAsk, HelmTell, Playback, Scene, SpaceKey, Spaces, Tune,
    VehicleBlocks, VehicleFrame, VehicleView,
};
use mw_world::BlockRegistry;
use std::collections::VecDeque;

/// 画面一帧多少毫秒。
pub const FRAME: u64 = 16;

/// 服务端和客户端，中间隔着一条慢线路。
pub struct Line {
    pub y: Yard,
    pub key: SpaceKey,
    fleet: Fleet,
    spaces: Spaces,
    playback: Playback,
    /// 单程要多久；`jitter` 是最多再慢多少。
    delay: u64,
    jitter: u64,
    now: u64,
    start: u64,
    heard: u64,
    up: VecDeque<(u64, HelmAsk)>,
    down: VecDeque<(u64, HelmTell)>,
    seen: VecDeque<(u64, VehicleFrame)>,
    dice: u64,
    /// 不是开车带来的位移，一帧里最大的一次。
    pub most: f64,
    /// 客户端手里的地形和服务端不一样时，用这一份。
    pub blind: Option<Yard>,
}

pub fn go(throttle: f32, steer: f32) -> Controls {
    Controls {
        throttle,
        steer,
        brake: false,
        manned: true,
        lift: 0.0,
    }
}

/// 停着，拉住刹车。
pub fn still() -> Controls {
    Controls {
        brake: true,
        ..go(0.0, 0.0)
    }
}

pub fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

impl Line {
    pub fn new(delay: u64, jitter: u64) -> Self {
        Self::with(Yard::new(), delay, jitter)
    }

    pub fn with(mut y: Yard, delay: u64, jitter: u64) -> Self {
        let core = y.car(CAR);
        let key = y.launch(core, Heading::East).unwrap();
        y.run(2.0);
        let start = y.ms;
        let mut line = Self {
            y,
            key,
            fleet: Fleet::new(Tune::default()),
            spaces: Spaces::new(),
            playback: Playback::default(),
            delay,
            jitter,
            now: 0,
            start,
            heard: 0,
            up: VecDeque::new(),
            down: VecDeque::new(),
            seen: VecDeque::new(),
            dice: 7,
            most: 0.0,
            blind: None,
        };
        let first = line.snap(true);
        line.look(&first);
        line
    }

    /// 服务端此刻的全部载具。
    fn snap(&self, blocks: bool) -> VehicleFrame {
        let y = &self.y;
        let view = |key: SpaceKey| {
            let cells = y.spaces.get(key).unwrap().cells();
            let name = |id| y.registry.def(id).unwrap().name.clone();
            let blocks = blocks.then(|| VehicleBlocks {
                names: cells.iter().map(|(_, id)| name(*id)).collect(),
                cells: (0..)
                    .zip(&cells)
                    .map(|(i, (p, _))| ([p.x, p.y, p.z], i))
                    .collect(),
            });
            VehicleView {
                key: key.0,
                revision: 1,
                core: y.fleet.core(key).map(|p| [p.x, p.y, p.z]),
                heading: y.fleet.heading(key).unwrap(),
                driver: (key == self.key).then_some(1),
                levers: [0.0; 3],
                pose: y.fleet.pose(key).unwrap(),
                blocks,
            }
        };
        VehicleFrame {
            now_ms: y.ms,
            vehicles: y.fleet.keys().map(view).collect(),
            ..VehicleFrame::default()
        }
    }

    fn look(&mut self, frame: &VehicleFrame) {
        let y = &self.y;
        let find = |n: &str| y.registry.lookup(n);
        self.playback
            .take(&mut self.fleet, &mut self.spaces, &y.catalog, frame, &find);
    }

    fn trip(&mut self) -> u64 {
        self.dice = self.dice.wrapping_mul(6364136223846793005).wrapping_add(1);
        self.delay + (self.dice >> 40) % (self.jitter + 1)
    }

    /// 走一帧画面。服务端每 50 毫秒走一次，按键每 48 毫秒报一次。
    pub fn frame(&mut self, seat: Option<Controls>) {
        self.now += FRAME;
        while self.up.front().is_some_and(|(at, _)| *at <= self.now) {
            let (_, ask) = self.up.pop_front().unwrap();
            let step = self.y.fleet.steps();
            let early = self.heard as i64 - step as i64;
            let turns = ask.turns.iter().filter(|(s, _)| *s > self.heard);
            self.y.fleet.plan(self.key, turns.copied());
            let first = self.heard == 0;
            self.heard = self.heard.max(ask.upto);
            let tell = HelmTell {
                key: self.key.0,
                upto: ask.upto,
                heard: self.heard,
                early: if first { 0 } else { early },
                step,
                pose: self.y.fleet.pose(self.key).unwrap(),
                share: None,
            };
            let at = self.now + self.trip();
            self.down.push_back((at, tell));
        }
        while self.start + self.now >= self.y.ms + 50 {
            self.y.ms += 50;
            let y = &mut self.y;
            y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
        }
        while self.down.front().is_some_and(|(at, _)| *at <= self.now) {
            let (_, tell) = self.down.pop_front().unwrap();
            self.playback.hear(&tell);
        }
        while self.seen.front().is_some_and(|(at, _)| *at <= self.now) {
            let (_, frame) = self.seen.pop_front().unwrap();
            self.look(&frame);
        }
        let was = self.fleet.shown(self.key).unwrap();
        let scene = Scene {
            fleet: &mut self.fleet,
            spaces: &self.spaces,
            catalog: &self.y.catalog,
            world: &self.blind.as_ref().unwrap_or(&self.y).world,
        };
        let dt = FRAME as f32 / 1000.0;
        self.playback.drive(&scene, seat.map(|c| (self.key, c)), dt);
        self.playback.show(&mut self.fleet, dt);
        let is = self.fleet.shown(self.key).unwrap();
        let guess = std::array::from_fn(|i| was.at[i] + was.velocity[i] * f64::from(dt));
        self.most = self.most.max(apart(guess, is.at));
        if self.now.is_multiple_of(48) {
            let at = self.now + self.trip();
            if self.now.is_multiple_of(96) {
                let at = self.now + self.trip();
                self.seen.push_back((at, self.snap(false)));
            }
            self.up.extend(self.playback.helm().map(|a| (at, a)));
        }
    }

    pub fn run(&mut self, seconds: f32, c: Controls) {
        for _ in 0..(seconds * 1000.0) as u64 / FRAME {
            self.frame(Some(c));
        }
    }

    pub fn mine(&self) -> [f64; 3] {
        self.fleet.shown(self.key).unwrap().at
    }

    pub fn truth(&self) -> [f64; 3] {
        self.y.fleet.pose(self.key).unwrap().at
    }
}
