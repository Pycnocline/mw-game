//! The editable workshop as the player's voxel view.

use super::{grid, Block, Cell};
use glam::IVec3;
use mw_player::{Medium, VoxelView};
use std::collections::BTreeMap;

/// `walls` closes the workshop volume for bodies. Aiming leaves it open and
/// only adds the indestructible floor that accepts placements.
pub struct Workshop<'a> {
    pub blocks: &'a BTreeMap<Cell, Block>,
    pub walls: bool,
}

impl VoxelView for Workshop<'_> {
    fn medium(&self, c: IVec3) -> Medium {
        let cell = c.to_array();
        if self.blocks.contains_key(&cell) {
            return Medium::Solid;
        }
        let [x, y, z] = cell;
        if self.walls {
            let open = (-10..10).contains(&x) && (-3..16).contains(&y) && (-8..9).contains(&z);
            return if open { Medium::Air } else { Medium::Solid };
        }
        if y == -4 && grid::inside([x, -3, z]) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }

    /// Hand mining time by kind. Cells without a block, such as the
    /// indestructible floor below the grid, cannot be mined.
    fn break_seconds(&self, c: IVec3) -> Option<f32> {
        let block = self.blocks.get(&c.to_array())?;
        Some(match block {
            Block::Cable | Block::Pipe => 0.0,
            Block::Grass => 0.3,
            Block::Plate => 0.5,
            Block::Generator | Block::Press | Block::Assembler | Block::Warehouse => 0.8,
            Block::Rock => 1.0,
        })
    }
}
