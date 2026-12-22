//! 测试场景：一个主世界、一个附着空间、一个人，逐帧推进。
use glam::Vec3;
use mw_motion::Pose;
use mw_player::testing::GridView;
use mw_player::{FrameInput, MoveInput, Player, PlayerConfig};
use mw_ring::RingShape;
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{SpaceKey, Spaces, Wrap};
use mw_space_walk::{Nearby, Outcome, Rider};
use mw_world::{BlockDef, BlockId, BlockPos, Registry};

pub const DT: f32 = 1.0 / 60.0;
pub const RING: Hold = Hold::Field {
    enter: 12.0,
    leave: 16.0,
};
const CAR: Hold = Hold::Touch { leave: 3.0 };

/// 一个主世界、一个附着空间、一个人。
pub struct Scene {
    pub reg: Registry,
    pub land: GridView,
    pub spaces: Spaces,
    pub key: SpaceKey,
    pub grid: Grid,
    pub hold: Hold,
    pub pose: Box<dyn Fn(f64) -> Pose>,
    pub time: f64,
    pub player: Player,
    pub rider: Rider,
}

impl Scene {
    pub fn new(grid: Grid, hold: Hold, pose: impl Fn(f64) -> Pose + 'static, feet: Vec3) -> Self {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("t:stone", 0)).unwrap();
        let mut spaces = Spaces::new();
        let key = spaces.create(match grid {
            Grid::Ring(_) => Wrap::new(480, 80),
            Grid::Straight => None,
        });
        Self {
            reg,
            land: GridView::flat(),
            spaces,
            key,
            grid,
            hold,
            pose: Box::new(pose),
            time: 0.0,
            player: Player::new(feet, PlayerConfig::default()),
            rider: Rider::default(),
        }
    }

    pub fn ring(pose: impl Fn(f64) -> Pose + 'static, feet: Vec3) -> Self {
        let mut s = Self::new(Grid::Ring(RingShape::standard()), RING, pose, feet);
        for u in 0..480 {
            for a in 0..80 {
                for h in -3..0 {
                    s.put(u, h, a);
                }
            }
        }
        s
    }

    /// 载具：11 × 11 的甲板，顶面在格子坐标 1。
    pub fn car(pose: impl Fn(f64) -> Pose + 'static, feet: Vec3) -> Self {
        let mut s = Self::new(Grid::Straight, CAR, pose, feet);
        for x in -5..=5 {
            for z in -5..=5 {
                s.put(x, 0, z);
            }
        }
        s
    }

    pub fn put(&mut self, x: i32, y: i32, z: i32) {
        let space = self.spaces.get_mut(self.key).unwrap();
        space.set(BlockPos::new(x, y, z), BlockId(1)).unwrap();
    }

    pub fn placed(&self) -> Placed {
        Placed {
            grid: self.grid,
            pose: (self.pose)(self.time),
        }
    }

    pub fn frame(&mut self, movement: MoveInput) -> Outcome {
        let input = FrameInput {
            movement,
            ..FrameInput::default()
        };
        let nearby = |placed| Nearby {
            key: self.key,
            space: self.spaces.get(self.key).unwrap(),
            placed,
            hold: self.hold,
            priority: 0,
        };
        let before = nearby(self.placed());
        match self.rider.current() {
            Some(_) => self.player.update(&before.view(&self.reg), &input, DT),
            None => self.player.update(&self.land, &input, DT),
        };
        self.time += f64::from(DT);
        let after = nearby(self.placed());
        self.rider
            .update(&mut self.player, &[after], &self.land, &self.reg, DT)
    }

    pub fn eye(&self) -> [f64; 3] {
        self.rider.camera(&self.player).0
    }
}
