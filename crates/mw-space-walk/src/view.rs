//! 空间里的方块，变成玩家看到的视图。
use crate::convert::{d3, f3, p3};
use glam::{DVec3, IVec3, Vec2, Vec3};
use mw_player::{Aabb, Bend, Medium, Surface, VoxelView, WorldView};
use mw_ring::{Cell, PlaceCheck, RingShape};
use mw_space::Grid;
use mw_space_store::Space;
use mw_world::{BlockRegistry, HarvestReq};

/// 一个空间的视图。没放过方块的地方是空气。
///
/// 大环另有两处不在方块数据里：表皮底下的骨架，以及圆弧边缘的地面。它们实心、挖不动。
pub struct SpaceView<'a, R: BlockRegistry> {
    cells: WorldView<'a, Space, R>,
    grid: Grid,
    down: Vec3,
}

impl<'a, R: BlockRegistry> SpaceView<'a, R> {
    /// 建立视图。`down` 是重力方向，按格子三个轴给出；大环传 [`Vec3::ZERO`]
    /// （真实受力由 `mw-physics` 随体系与接触求解计算），水平平台传 [`Vec3::NEG_Y`]，
    /// 倾斜的载具传外层的正下方换到格子里的结果。
    #[must_use]
    pub fn new(space: &'a Space, registry: &'a R, grid: Grid, down: Vec3) -> Self {
        Self {
            cells: WorldView::new(space, registry),
            grid,
            down,
        }
    }

    /// 绑定启动时冻结的只读物理注册表，使空间内方块也能按登记表解析材质。
    #[must_use]
    pub fn with_physics(mut self, physics: &'a mw_physics::PhysicsRegistry) -> Self {
        self.cells = self.cells.with_physics(physics);
        self
    }

    /// 空间网格形状。
    #[must_use]
    pub fn grid(&self) -> Grid {
        self.grid
    }

    fn ring(&self) -> Option<&RingShape> {
        match &self.grid {
            Grid::Straight => None,
            Grid::Ring(ring) => Some(ring),
        }
    }

    /// 骨架或边缘地面。
    fn frame(&self, c: IVec3) -> bool {
        self.ring().is_some_and(|ring| ring.is_frame(cell(c)))
    }

    fn editable(&self, c: IVec3) -> bool {
        self.ring().is_none_or(|ring| ring.buildable(cell(c)))
    }

    fn placeable(&self, c: IVec3) -> bool {
        self.ring().is_none_or(|ring| ring.placeable(cell(c)))
    }

    /// 校验能否在该格放置方块（区分边缘/骨架不可建与内甲板超限）。
    #[must_use]
    pub fn check_place(&self, c: IVec3) -> PlaceCheck {
        self.ring()
            .map_or(PlaceCheck::Allowed, |ring| ring.check_place(cell(c)))
    }
}

fn cell(c: IVec3) -> Cell {
    Cell {
        u: c.x,
        h: c.y,
        s: c.z,
    }
}

impl<R: BlockRegistry> VoxelView for SpaceView<'_, R> {
    fn medium(&self, c: IVec3) -> Medium {
        if self.frame(c) {
            Medium::Solid
        } else {
            self.cells.medium(c)
        }
    }

    fn surface(&self, c: IVec3) -> Surface {
        if self.frame(c) {
            Surface::Plain
        } else {
            self.cells.surface(c)
        }
    }

    fn material(&self, c: IVec3) -> mw_physics::MaterialId {
        if self.frame(c) {
            Surface::Plain.material_id()
        } else {
            self.cells.material(c)
        }
    }

    fn current(&self, c: IVec3) -> Vec2 {
        if self.frame(c) {
            Vec2::ZERO
        } else {
            self.cells.current(c)
        }
    }

    fn bend(&self) -> Option<&dyn Bend> {
        self.ring().map(|_| self as &dyn Bend)
    }

    fn down(&self) -> Vec3 {
        self.down
    }

    fn selectable(&self, c: IVec3) -> bool {
        !self.frame(c) && self.cells.selectable(c)
    }

    fn selection_boxes(&self, c: IVec3) -> Option<Vec<Aabb>> {
        if self.frame(c) {
            None
        } else {
            self.cells.selection_boxes(c)
        }
    }

    fn solid_height(&self, c: IVec3) -> f32 {
        if self.frame(c) {
            1.0
        } else {
            self.cells.solid_height(c)
        }
    }

    fn break_seconds(&self, c: IVec3) -> Option<f32> {
        (self.editable(c) && !self.frame(c))
            .then(|| self.cells.break_seconds(c))
            .flatten()
    }

    fn harvest_req(&self, c: IVec3) -> Option<HarvestReq> {
        self.cells.harvest_req(c)
    }

    fn usable(&self, c: IVec3) -> bool {
        !self.frame(c) && self.cells.usable(c)
    }

    fn in_bounds(&self, c: IVec3) -> bool {
        self.placeable(c)
    }
}

impl<R: BlockRegistry> Bend for SpaceView<'_, R> {
    fn pace(&self, at: DVec3) -> Vec3 {
        f3(self.grid.pace(at.to_array(), [1.0; 3]))
    }

    fn sight(&self, from: DVec3, dir: Vec3, distance: f32) -> DVec3 {
        p3(self
            .grid
            .sight(from.to_array(), d3(dir), f64::from(distance)))
    }
}
