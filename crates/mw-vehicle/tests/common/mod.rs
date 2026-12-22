//! 几个测试文件共用的地形和小载具。
#![allow(dead_code)]
use mw_motion::Pose;
use mw_vehicle::{Cell, Cell3, Controls, CraftId, Grid, Ground, Part, Tune, World};

pub const DT: f32 = 1.0 / 60.0;

/// 用函数描述的地形。
pub struct Land {
    pub solid: fn(Cell3) -> bool,
    pub toughness: f32,
    pub sea: Option<f32>,
}

impl Land {
    pub fn new(solid: fn(Cell3) -> bool) -> Self {
        Self {
            solid,
            toughness: 1e9,
            sea: None,
        }
    }

    pub fn flat() -> Self {
        Self::new(|c| c[1] < 0)
    }

    pub fn sky() -> Self {
        Self::new(|_| false)
    }

    pub fn sea() -> Self {
        Self {
            sea: Some(0.0),
            ..Self::new(|c| c[1] < -40)
        }
    }
}

impl Ground for Land {
    fn solid(&self, at: Cell3) -> bool {
        (self.solid)(at)
    }
    fn toughness(&self, _: Cell3) -> f32 {
        self.toughness
    }
    fn water(&self, _: Cell3, _: i32) -> Option<f32> {
        self.sea
    }
}

pub fn world() -> World {
    World::new(DT, Tune::default())
}

pub fn at(x: f64, y: f64, z: f64) -> Pose {
    Pose {
        at: [x, y, z],
        ..Pose::REST
    }
}

pub fn fill(g: &mut Grid, lo: Cell3, hi: Cell3, cell: Cell) {
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                g.set([x, y, z], cell);
            }
        }
    }
}

pub fn slab(size: Cell3, cell: Cell) -> Grid {
    let mut g = Grid::new();
    fill(&mut g, [0; 3], size.map(|v| v - 1), cell);
    g
}

/// 四轮小车，一台发动机。
pub fn car() -> Grid {
    let mut g = Grid::new();
    fill(&mut g, [-1, 1, -3], [1, 1, 3], Cell::block(0.6, 60.0));
    for x in [-2, 2] {
        for z in [-3, 3] {
            g.set([x, 1, z], Cell::block(0.6, 60.0));
            g.set([x, 0, z], Cell::part(0.5, 60.0, Part::Wheel));
        }
    }
    g.set([0, 2, 0], Cell::part(1.5, 60.0, Part::Engine));
    g
}

/// 开口木船。
pub fn boat() -> Grid {
    let wood = Cell::block(0.5, 60.0);
    let mut g = Grid::new();
    fill(&mut g, [-2, 0, -4], [2, 2, 4], wood);
    for x in -1..=1 {
        for y in 1..=2 {
            for z in -3..=3 {
                g.remove([x, y, z]);
            }
        }
    }
    g
}

pub fn drive(throttle: f32, steer: f32) -> Controls {
    Controls {
        throttle,
        steer,
        brake: false,
        manned: true,
        ..Controls::default()
    }
}

pub fn run(w: &mut World, land: &Land, steps: usize) -> usize {
    (0..steps).map(|_| w.step(land).len()).sum()
}

pub fn place(w: &World, id: CraftId) -> [f64; 3] {
    w.pose(id).expect("还在").at
}

pub fn speed(w: &World, id: CraftId) -> f64 {
    let v = w.pose(id).expect("还在").velocity;
    v.iter().map(|v| v * v).sum::<f64>().sqrt()
}
