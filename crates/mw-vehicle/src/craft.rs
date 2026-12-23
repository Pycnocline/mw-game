//! 一辆载具：格子、求解器里的刚体，以及从格子算出来的缓存。
use crate::cell::Cell3;
use crate::dense::Dense;
use crate::drive::{Controls, Works};
use crate::grid::{mid, Grid};
use crate::seal::rooms_in;
use crate::skin::{faces, holds, point, Face, Hold};
use crate::terrain::SIDE;
use crate::tune::Tune;
use crate::wheel::{self, Press, Wheel};
use rapier3d::math::Matrix;
use rapier3d::prelude::{
    Collider, ColliderBuilder, IVector, MassProperties, RigidBodyHandle, Vector,
};
use std::collections::{BTreeMap, BTreeSet};

/// 载具编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CraftId(pub u32);

/// 仪表盘和调试要看的数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    /// 总质量。
    pub mass: f32,
    /// 质心，格子坐标。
    pub center: [f32; 3],
    /// 气室温度，0 到 1。
    pub heat: f32,
    /// 气室满温升力除以自重。大于 1 才飞得起来。
    pub buoyant: f32,
    /// 船舱进水的平均程度，0 到 1。
    pub flood: f32,
    /// 抬头起飞至少要多快；没有机翼的没有。
    pub takeoff: Option<f32>,
    /// 停稳休眠了。休眠的载具几乎不花计算。
    pub asleep: bool,
}

/// 格子和姿态之外还要存的东西。读档时交给 [`crate::World::recall`]，否则船里的水会凭空消失。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    /// 操作杆的位置。
    pub controls: Controls,
    /// 车轮的转向和悬挂。
    pub wheels: Vec<Wheel>,
    /// 各舱室进了多少水，次序由格子决定。
    pub flood: Vec<f32>,
}

pub(crate) struct Craft {
    pub grid: Grid,
    pub body: RigidBodyHandle,
    pub controls: Controls,
    pub wheels: Vec<Wheel>,
    pub works: Works,
    /// 电动机一共分到几台的电。
    pub current: f32,
    pub faces: Vec<Face>,
    pub solids: Vec<Vector>,
    pub holds: Vec<Hold>,
    pub mass: f32,
    pub center: Vector,
    pub heat: f32,
    /// 质心到最远格角的距离，用来决定装入多大范围的地形。
    pub reach: f32,
    /// 按 16 格切开的各段：中心和半边长。细长的载具不用整个球那么大的地形。
    pub pieces: Vec<(Vector, Vector)>,
    /// 登记在用的地形块，以及其中还没装的。
    pub chunks: BTreeSet<Cell3>,
    pub todo: Vec<Cell3>,
    /// 再走多远要重新算用哪些地形块。
    pub slack: f32,
    /// 车轮压在别的载具上的力，那辆醒着时要一直给它。
    pub presses: Vec<Press>,
    /// 是否为无核心下落体：锁住转动，不自碎也不撞碎地形。
    pub loose: bool,
}

impl Craft {
    pub fn new(grid: Grid, body: RigidBodyHandle, tune: &Tune, loose: bool) -> Self {
        let mut c = Self {
            grid,
            body,
            controls: Controls::default(),
            wheels: Vec::new(),
            works: Works::default(),
            current: 0.0,
            faces: Vec::new(),
            solids: Vec::new(),
            holds: Vec::new(),
            mass: 0.0,
            center: Vector::ZERO,
            heat: 0.0,
            reach: 1.0,
            pieces: Vec::new(),
            chunks: BTreeSet::new(),
            todo: Vec::new(),
            slack: 0.0,
            presses: Vec::new(),
            loose,
        };
        c.refresh(tune);
        c
    }

    /// 格子变了之后重算缓存。舱室的进水程度按边沿对上号的保留。
    pub fn refresh(&mut self, tune: &Tune) {
        let Some(m) = self.grid.mass() else { return };
        self.mass = m.mass;
        self.center = point(m.center);
        self.works = Works::read(&self.grid, self.center);
        self.wheels = wheel::read(&self.grid, &self.wheels, tune.travel);
        let Some(dense) = Dense::new(&self.grid) else {
            return;
        };
        let rooms = rooms_in(&dense);
        self.faces = faces(&self.grid, &dense, &rooms);
        let old = std::mem::replace(&mut self.holds, holds(&rooms));
        for h in &mut self.holds {
            if let Some(o) = old.iter().find(|o| o.lip == h.lip && h.lip.is_some()) {
                h.flood = o.flood;
            }
        }
        self.solids = self
            .grid
            .iter()
            .filter(|(_, c)| c.solid)
            .map(|(c, _)| point(mid(c)))
            .collect();
        if let Some((lo, hi)) = self.grid.bounds() {
            let far = |i: usize| (hi[i] as f32 + 1.0 - m.center[i]).max(m.center[i] - lo[i] as f32);
            self.reach = Vector::new(far(0), far(1), far(2)).length();
        }
        let mut boxes: BTreeMap<Cell3, (Cell3, Cell3)> = BTreeMap::new();
        for (c, _) in self.grid.iter() {
            let (lo, hi) = boxes.entry(c.map(|v| v.div_euclid(SIDE))).or_insert((c, c));
            for i in 0..3 {
                lo[i] = lo[i].min(c[i]);
                hi[i] = hi[i].max(c[i]);
            }
        }
        self.pieces = boxes
            .into_values()
            .map(|(lo, hi)| {
                let (a, b) = (point(mid(lo)), point(mid(hi)));
                ((a + b) * 0.5, (b - a) * 0.5 + Vector::splat(0.5))
            })
            .collect();
        self.slack = 0.0;
    }

    pub fn memory(&self) -> Memory {
        Memory {
            controls: self.controls,
            wheels: self.wheels.clone(),
            flood: self.holds.iter().map(|h| h.flood).collect(),
        }
    }

    pub fn recall(&mut self, m: &Memory) {
        self.controls = m.controls.clean();
        for w in &mut self.wheels {
            if let Some(o) = m.wheels.iter().find(|o| o.cell == w.cell) {
                *w = *o;
            }
        }
        for (h, &f) in self.holds.iter_mut().zip(&m.flood) {
            h.flood = if f.is_finite() {
                f.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
    }

    pub fn mass_properties(&self) -> Option<MassProperties> {
        let m = self.grid.mass()?;
        let [xx, yy, zz, xy, xz, yz] = m.inertia;
        let t = Matrix::from_cols(
            Vector::new(xx, xy, xz),
            Vector::new(xy, yy, yz),
            Vector::new(xz, yz, zz),
        );
        Some(MassProperties::with_inertia_matrix(
            point(m.center),
            m.mass,
            t,
        ))
    }

    /// 碰撞外形。质量由刚体单独给，外形自己不带重量。
    pub fn collider(&self) -> Option<Collider> {
        let cells: Vec<IVector> = self
            .grid
            .iter()
            .filter(|(_, c)| c.solid)
            .map(|(c, _)| IVector::new(c[0], c[1], c[2]))
            .collect();
        (!cells.is_empty()).then(|| {
            ColliderBuilder::voxels(Vector::splat(1.0), &cells)
                .friction(0.5)
                .density(0.0)
                .build()
        })
    }

    pub fn full_lift(&self, tune: &Tune) -> f32 {
        let cells: usize = self
            .holds
            .iter()
            .filter(|h| h.gas)
            .map(|h| h.cells.len())
            .sum();
        cells as f32 * tune.gas_lift
    }

    pub fn status(&self, asleep: bool, tune: &Tune) -> Status {
        let (mut wet, mut all) = (0.0, 0.0);
        for h in self.holds.iter().filter(|h| !h.gas) {
            wet += h.flood * h.cells.len() as f32;
            all += h.cells.len() as f32;
        }
        Status {
            mass: self.mass,
            center: self.center.into(),
            heat: self.heat,
            buoyant: self.full_lift(tune) / (self.mass * tune.gravity),
            flood: if all > 0.0 { wet / all } else { 0.0 },
            takeoff: self.works.takeoff_speed(self.mass, tune),
            asleep,
        }
    }
}
