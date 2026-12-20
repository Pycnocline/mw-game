//! 供测试和演示使用的小型世界：y < floor_y 全为实心，另可加方块与液体。

use crate::voxel::{Medium, VoxelView};
use glam::IVec3;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct GridView {
    pub solids: HashMap<IVec3, f32>,
    pub liquids: HashSet<IVec3>,
    pub hard: HashSet<IVec3>,
    pub usable: HashSet<IVec3>,
    /// 不实心但能选中、能挖的格（花草）。
    pub plants: HashSet<IVec3>,
    pub break_time: f32,
    /// 小于此高度的格都是实心。
    pub floor_y: i32,
}

impl GridView {
    pub fn flat() -> Self {
        Self {
            break_time: 1.0,
            floor_y: 0,
            ..Self::default()
        }
    }

    pub fn block(&mut self, x: i32, y: i32, z: i32) {
        self.solids.insert(IVec3::new(x, y, z), 1.0);
    }

    pub fn slab(&mut self, x: i32, y: i32, z: i32, h: f32) {
        self.solids.insert(IVec3::new(x, y, z), h);
    }

    pub fn water_box(&mut self, lo: IVec3, hi: IVec3) {
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    self.liquids.insert(IVec3::new(x, y, z));
                }
            }
        }
    }
}

impl VoxelView for GridView {
    fn medium(&self, c: IVec3) -> Medium {
        if c.y < self.floor_y || self.solids.contains_key(&c) {
            Medium::Solid
        } else if self.liquids.contains(&c) {
            Medium::Liquid
        } else {
            Medium::Air
        }
    }

    fn solid_height(&self, c: IVec3) -> f32 {
        self.solids.get(&c).copied().unwrap_or(1.0)
    }

    fn break_seconds(&self, c: IVec3) -> Option<f32> {
        (!self.hard.contains(&c)).then_some(self.break_time)
    }

    fn usable(&self, c: IVec3) -> bool {
        self.usable.contains(&c)
    }

    fn selectable(&self, c: IVec3) -> bool {
        self.plants.contains(&c)
    }
}
