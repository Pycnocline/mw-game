//! 载具的增、删、改和摆放。外面来的数都在这里检查，不合格的不进求解器。
use crate::cell::{Cell, Cell3};
use crate::craft::{Craft, CraftId};
use crate::grid::{mid, Grid};
use crate::skin::point;
use crate::terrain::Parts;
use crate::world::{vector, Event, World};
use mw_motion::Pose;
use rapier3d::prelude::{ColliderHandle, RigidBodyBuilder, Rotation, Vector};
use std::collections::BTreeSet;

/// 一条边最长多少格。
pub const LONGEST: i32 = 192;
/// 包围盒最大体积，格。舱室搜索按它分配内存。
pub const ROOMIEST: i64 = 1 << 21;
/// 离原点多远以内算得准，格。更远时由宿主把原点挪过来。
pub const FARTHEST: f64 = 262_144.0;

/// 为什么没有照办。这时什么都没变。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refuse {
    /// 没有这辆载具。
    Missing,
    /// 一格实心方块也没有，或总质量是零。
    Empty,
    /// 有的格子质量或耐撞不是正常的数。
    BadCell,
    /// 比 [`LONGEST`] 长，或包围盒超过 [`ROOMIEST`]。
    TooBig,
    /// 格子没有连成一整块。
    Apart,
    /// 姿态里有不正常的数，或离原点超过 [`FARTHEST`]。
    BadPose,
}

fn check_size(grid: &Grid) -> Result<(), Refuse> {
    let (lo, hi) = grid.bounds().ok_or(Refuse::Empty)?;
    let size: [i64; 3] = std::array::from_fn(|i| i64::from(hi[i]) - i64::from(lo[i]) + 1);
    let far = lo.iter().chain(&hi).any(|v| v.abs() > 4 * LONGEST);
    if far
        || size.iter().any(|&s| s > i64::from(LONGEST))
        || size.iter().product::<i64>() > ROOMIEST
    {
        return Err(Refuse::TooBig);
    }
    Ok(())
}

fn check_cell(c: &Cell) -> Result<(), Refuse> {
    let fine = c.mass.is_finite() && c.mass >= 0.0 && c.mass < 1e4 && c.toughness >= 0.0;
    fine.then_some(()).ok_or(Refuse::BadCell)
}

fn check_grid(grid: &Grid) -> Result<(), Refuse> {
    check_size(grid)?;
    grid.iter().try_for_each(|(_, c)| check_cell(c))?;
    if !grid.is_body() {
        return Err(Refuse::Empty);
    }
    Ok(())
}

fn check_pose(p: &Pose) -> Result<(), Refuse> {
    let q = p.turn.0;
    let size: f64 = q.iter().map(|v| v * v).sum();
    let fine = p.at.iter().all(|v| v.abs() < FARTHEST)
        && p.velocity.iter().chain(&p.spin).all(|v| v.is_finite())
        && size.is_finite()
        && size > 1e-6;
    fine.then_some(()).ok_or(Refuse::BadPose)
}

impl World {
    /// 放一辆载具。
    ///
    /// # Errors
    ///
    /// 格子或姿态不合格时返回原因，见 [`Refuse`]。
    pub fn add(&mut self, grid: Grid, pose: &Pose) -> Result<CraftId, Refuse> {
        self.add_with(grid, pose, false)
    }

    /// 放一个无核心下落体：锁住转动、不自碎、不撞碎地形。
    ///
    /// # Errors
    ///
    /// 格子或姿态不合格时返回原因，见 [`Refuse`]。
    pub fn add_loose(&mut self, grid: Grid, pose: &Pose) -> Result<CraftId, Refuse> {
        self.add_with(grid, pose, true)
    }

    fn add_with(&mut self, grid: Grid, pose: &Pose, loose: bool) -> Result<CraftId, Refuse> {
        check_grid(&grid)?;
        check_pose(pose)?;
        if !grid.is_whole() {
            return Err(Refuse::Apart);
        }
        Ok(self.insert(grid, pose, loose))
    }

    fn insert(&mut self, grid: Grid, pose: &Pose, loose: bool) -> CraftId {
        let mut builder = RigidBodyBuilder::dynamic()
            .ccd_enabled(true)
            // 连续碰撞对大块的方块外形不够可靠，再加上提前量，见测试 `fast_body_stops_at_wall`。
            .soft_ccd_prediction(8.0);
        if loose {
            builder = builder.lock_rotations();
        }
        let handle = self.bodies.insert(builder.build());
        let id = CraftId(self.next);
        self.next += 1;
        self.crafts
            .insert(id, Craft::new(grid, handle, &self.tune, loose));
        self.attach(id);
        self.place(id, pose);
        id
    }

    /// 按当前格子重建碰撞外形和质量。
    fn attach(&mut self, id: CraftId) {
        let Some(craft) = self.crafts.get(&id) else {
            return;
        };
        let old: Vec<ColliderHandle> = self.bodies[craft.body].colliders().to_vec();
        for h in old {
            self.owners.remove(&h);
            self.colliders
                .remove(h, &mut self.islands, &mut self.bodies, &mut self.soft, true);
        }
        if let Some(c) = craft.collider() {
            let h = self
                .colliders
                .insert_with_parent(c, craft.body, &mut self.bodies);
            self.owners.insert(h, id);
        }
        if let Some(m) = craft.mass_properties() {
            let b = &mut self.bodies[craft.body];
            b.set_additional_mass_properties(m, true);
            b.recompute_mass_properties_from_colliders(&self.colliders);
        }
    }

    /// 移除一辆，返回它的格子。
    pub fn remove(&mut self, id: CraftId) -> Option<Grid> {
        self.motion.remove(&id);
        let mut craft = self.crafts.remove(&id)?;
        self.terrain
            .hold(&mut craft.chunks, BTreeSet::new(), self.now);
        self.owners.retain(|_, v| *v != id);
        self.bodies.remove(
            craft.body,
            &mut self.islands,
            &mut self.colliders,
            &mut self.joints,
            &mut self.multi,
            &mut self.soft,
            true,
        );
        Some(craft.grid)
    }

    /// 改载具的一格：`None` 是拿走。断开的部分会成为新载具。返回发生的事。
    ///
    /// # Errors
    ///
    /// 见 [`World::edit_many`]。
    pub fn edit(
        &mut self,
        id: CraftId,
        at: Cell3,
        cell: Option<Cell>,
    ) -> Result<Vec<Event>, Refuse> {
        self.edit_many(id, &[(at, cell)])
    }

    /// 一次改很多格，只重算一遍，比逐格改快得多。
    ///
    /// # Errors
    ///
    /// 载具不存在、方块的数不正常或改完太大时返回原因，这时一格也没改。
    pub fn edit_many(
        &mut self,
        id: CraftId,
        changes: &[(Cell3, Option<Cell>)],
    ) -> Result<Vec<Event>, Refuse> {
        let craft = self.crafts.get_mut(&id).ok_or(Refuse::Missing)?;
        changes
            .iter()
            .filter_map(|(_, c)| c.as_ref())
            .try_for_each(check_cell)?;
        let mut undo = Vec::with_capacity(changes.len());
        for &(at, cell) in changes {
            undo.push((at, craft.grid.put(at, cell)));
        }
        if !craft.grid.is_empty() {
            if let Err(e) = check_size(&craft.grid) {
                for (at, was) in undo.into_iter().rev() {
                    craft.grid.put(at, was);
                }
                return Err(e);
            }
        }
        let mut events = Vec::new();
        self.settle(id, &mut events);
        Ok(events)
    }

    /// 格子变过之后：重算质量和外形，处理断开，运动状态按质心守恒。
    pub(crate) fn settle(&mut self, id: CraftId, events: &mut Vec<Event>) {
        let Some(craft) = self.crafts.get(&id) else {
            return;
        };
        let pose = self.pose_of(craft);
        let b = &self.bodies[craft.body];
        let (at, turn) = (b.translation(), *b.rotation());
        if craft.grid.is_whole() && craft.grid.is_body() {
            if let Some(craft) = self.crafts.get_mut(&id) {
                craft.refresh(&self.tune);
            }
            self.attach(id);
            self.place(id, &pose);
            return;
        }
        // 没有实心方块的碎块（单个车轮、螺旋桨）撑不起一个刚体，当作掉落。
        let (whole, loose): (Vec<Grid>, Vec<Grid>) =
            craft.grid.split().into_iter().partition(Grid::is_body);
        for (cell, was) in loose.iter().flat_map(Grid::iter) {
            events.push(Event::CellBroken {
                craft: id,
                cell,
                was: *was,
                at: (at + turn * point(mid(cell))).into(),
            });
        }
        let mut parts = whole.into_iter();
        let Some(main) = parts.next() else {
            self.remove(id);
            events.push(Event::Gone(id));
            return;
        };
        if let Some(craft) = self.crafts.get_mut(&id) {
            craft.grid = main;
            craft.refresh(&self.tune);
        }
        self.attach(id);
        self.place(id, &pose);
        for part in parts {
            let into = self.insert(part, &pose, false);
            events.push(Event::Split { from: id, into });
        }
    }

    /// 直接摆到某个姿态：读档、传送、联机校正用。太快的速度会压到 [`crate::Tune::top_speed`]。
    ///
    /// # Errors
    ///
    /// 载具不存在，或姿态里有不正常的数。
    pub fn set_pose(&mut self, id: CraftId, pose: &Pose) -> Result<(), Refuse> {
        check_pose(pose)?;
        if !self.crafts.contains_key(&id) {
            return Err(Refuse::Missing);
        }
        self.place(id, pose);
        Ok(())
    }

    fn place(&mut self, id: CraftId, pose: &Pose) {
        self.motion.remove(&id);
        let Some(c) = self.crafts.get_mut(&id) else {
            return;
        };
        c.slack = 0.0;
        for w in &mut c.wheels {
            w.grab = None;
        }
        let [x, y, z, w] = pose.turn.0.map(|v| v as f32);
        let b = &mut self.bodies[c.body];
        let turn = Rotation::from_xyzw(x, y, z, w).normalize();
        let spin = vector(pose.spin).clamp_length_max(self.tune.top_spin);
        // 原点速度换成质心速度。
        let v: Vector = vector(pose.velocity) + spin.cross(turn * c.center);
        b.set_translation(vector(pose.at), true);
        b.set_rotation(turn, true);
        b.set_angvel(spin, true);
        b.set_linvel(v.clamp_length_max(self.tune.top_speed), true);
    }

    /// 求解器里改碰撞体要用到的几样。
    pub(crate) fn parts(&mut self) -> (&mut crate::terrain::Terrain, Parts<'_>) {
        (
            &mut self.terrain,
            Parts {
                colliders: &mut self.colliders,
                islands: &mut self.islands,
                bodies: &mut self.bodies,
                soft: &mut self.soft,
            },
        )
    }
}
