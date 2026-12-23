//! 把 `mw-world` 的世界和注册表接成玩家看到的 [`VoxelView`]。

use crate::cell::CellVec;
use crate::collide::Aabb;
use crate::voxel::{Medium, Surface, VoxelView};
use glam::{DVec3, Vec2};
use mw_physics::{MaterialId, PhysicsRegistry};
use mw_world::block::UNBREAKABLE;
use mw_world::{drift, BlockAccess, BlockPos, BlockRegistry, HarvestReq};

pub struct WorldView<'a, W: BlockAccess, R: BlockRegistry> {
    pub world: &'a W,
    pub registry: &'a R,
    physics: Option<&'a PhysicsRegistry>,
}

impl<'a, W: BlockAccess, R: BlockRegistry> WorldView<'a, W, R> {
    pub fn new(world: &'a W, registry: &'a R) -> Self {
        Self {
            world,
            registry,
            physics: None,
        }
    }

    /// 绑定启动时冻结的只读物理注册表，使 [`VoxelView::material`] 优先按方块名查表。
    pub fn with_physics(mut self, physics: &'a PhysicsRegistry) -> Self {
        self.physics = Some(physics);
        self
    }
}

fn pos(c: CellVec) -> BlockPos {
    BlockPos::new(c.x, c.y, c.z)
}

fn local(b: mw_world::state::Aabb) -> Aabb {
    let (min, max) = b.to_f32();
    let wide = |v: [f32; 3]| DVec3::from(v.map(f64::from));
    Aabb {
        min: wide(min),
        max: wide(max),
    }
}

impl<W: BlockAccess, R: BlockRegistry> VoxelView for WorldView<'_, W, R> {
    /// 未加载的区块按实心处理，玩家不会掉进尚未生成的地面。
    fn medium(&self, c: CellVec) -> Medium {
        match self.world.block(pos(c)) {
            None => Medium::Solid,
            Some(id) if self.registry.is_solid(id) => Medium::Solid,
            Some(id) => match self.registry.fluid_class(id) {
                Some(mw_world::FluidClass::Lava) => Medium::Lava,
                Some(mw_world::FluidClass::Water) => Medium::Liquid,
                None => Medium::Air,
            },
        }
    }

    fn surface(&self, c: CellVec) -> Surface {
        let def = self
            .world
            .block(pos(c))
            .and_then(|id| self.registry.def(id));
        let name = def.map_or("", |d| d.name.as_str());
        match name.strip_prefix("base:").unwrap_or(name) {
            "ice" | "pack_ice" | "blue_ice" => Surface::Ice,
            "sand" | "red_sand" | "gravel" => Surface::Sand,
            "clay" | "silt" => Surface::Mud,
            "snow" => Surface::Snow,
            _ => Surface::Plain,
        }
    }

    fn material(&self, c: CellVec) -> MaterialId {
        if let Some(physics) = self.physics {
            if let Some(def) = self
                .world
                .block(pos(c))
                .and_then(|id| self.registry.def(id))
            {
                if let Some(mat) = physics.block_material(&def.name) {
                    return mat.clone();
                }
            }
        }
        self.surface(c).material_id()
    }

    fn current(&self, c: CellVec) -> Vec2 {
        drift(self.world, self.registry, pos(c)).into()
    }

    fn fluid_height(&self, c: CellVec) -> f32 {
        let p = pos(c);
        let Some(info) = mw_world::fluid_at(self.world, self.registry, p) else {
            return 1.0;
        };
        if mw_world::fluid::is_full(self.world, self.registry, p, info) {
            1.0
        } else {
            mw_world::level_height(info.level)
        }
    }

    /// 看得见、不实心、不是液体本身的方块（植物、火把、水草）：准星能选中，也能挖。
    fn selectable(&self, c: CellVec) -> bool {
        self.world.block(pos(c)).is_some_and(|id| {
            self.registry.def(id).is_some_and(|d| {
                d.visible && !d.solid && (!d.liquid || self.registry.submerged_in(id).is_some())
            })
        })
    }

    fn selection_boxes(&self, c: CellVec) -> Option<Vec<Aabb>> {
        let boxes = mw_world::selection_boxes(self.world, self.registry, pos(c))?;
        Some(boxes.into_iter().map(local).collect())
    }

    fn collision_boxes(&self, c: CellVec) -> Option<Vec<Aabb>> {
        let boxes = mw_world::walk::walk_boxes(self.world, self.registry, pos(c))?;
        Some(boxes.into_iter().map(local).collect())
    }

    fn climb_boxes(&self, c: CellVec) -> Vec<Aabb> {
        let boxes = mw_world::hull::climb_boxes(self.world, self.registry, pos(c));
        boxes.into_iter().map(local).collect()
    }

    fn climbable(&self, c: CellVec) -> bool {
        self.world.block(pos(c)).is_some_and(|id| {
            self.registry
                .def(id)
                .is_some_and(|d| mw_world::walk::is_climbable(&d.name))
        })
    }

    fn break_seconds(&self, c: CellVec) -> Option<f32> {
        let id = self.world.block(pos(c))?;
        let ms = self.registry.def(id)?.break_ms;
        (ms != UNBREAKABLE).then(|| ms as f32 / 1000.0)
    }

    fn harvest_req(&self, c: CellVec) -> Option<HarvestReq> {
        let id = self.world.block(pos(c))?;
        self.registry.harvest(id)
    }

    fn usable(&self, c: CellVec) -> bool {
        self.world
            .block(pos(c))
            .is_some_and(|id| self.registry.is_usable(id))
    }

    /// 空气、液体和一碰就碎的花草能被新方块顶掉；要花时间挖的小件（信号线、火把）不能。
    fn replaceable(&self, c: CellVec) -> bool {
        self.world.block(pos(c)).is_some_and(|id| {
            let def = self.registry.def(id);
            id == mw_world::AIR || def.is_none_or(|d| !d.solid && (d.liquid || d.break_ms == 0))
        })
    }

    /// 未加载区块不可放置。
    fn in_bounds(&self, c: CellVec) -> bool {
        self.world.block(pos(c)).is_some()
    }
}
