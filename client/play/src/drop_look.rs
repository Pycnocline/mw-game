//! What dropped items look like: the play layer decides, the renderer draws.
//!
//! A drop of a block item is a small cube with the block's real tiles; any
//! other item is a flat sprite of its icon. Everything here is plain data from
//! `mw_scene::voxel::drops`, so no GPU type reaches the game logic.

use crate::game::VoxelGame;
use mw_scene::voxel::drops::{bob, copies_for, spin, DropInstance, DropShape};
use mw_world::BlockPos;

impl VoxelGame {
    /// Every loose item as a drawable instance, for `drop_meshes`. `phase`
    /// shifts the spin and bob of each drop by its own id so a pile does not
    /// move in lockstep.
    pub fn drop_instances(&self) -> Vec<DropInstance> {
        let items = &self.dim.simulation.state().base.items;
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        let world = self.dim.streamer.world();
        self.loose_items()
            .filter_map(|d| {
                let key = match crate::dropped::item_def(items, d.item) {
                    Some(def) => def.key.as_str(),
                    None if self.remote_life.is_some() => "missing",
                    _ => return None,
                };
                let block = format!("base:{key}");
                let shape = match blocks.get(&block) {
                    Some(tiles) => DropShape::Cube { tiles: *tiles },
                    None => DropShape::Sprite {
                        tile: self.icon_slot(&block),
                    },
                };
                let age = d.age + d.id as f32 * 0.37;
                let at = BlockPos::new(
                    d.pos[0].floor() as i32,
                    (d.pos[1] + 0.2).floor() as i32,
                    d.pos[2].floor() as i32,
                );
                let light = world.light_or_sky(at, self.registry());
                Some(DropInstance {
                    pos: d.pos,
                    yaw: spin(age),
                    lift: bob(age),
                    shape,
                    copies: copies_for(d.count),
                    block_light: light.block * 17,
                    sky_light: light.sky * 17,
                })
            })
            .collect()
    }

    /// Resident slot of an item's icon, by item key such as `base:stone`;
    /// the missing tile when the pack has no icon for it.
    pub fn icon_slot(&self, key: &str) -> u16 {
        self.models.icon_id(key).map_or(0, |id| self.slots.slot(id))
    }

    /// Drops `count` of the item with the given key (such as `stone`) at `pos`.
    /// False when the item table has no such key. For tools and demos.
    pub fn drop_by_key(&mut self, pos: [f32; 3], key: &str, count: u32) -> bool {
        let (id, max) = {
            let items = &self.dim.simulation.state().base.items;
            let Some(id) = items.id(key) else {
                return false;
            };
            (id, items.max_stack(id))
        };
        let Some(state) = self.dim.simulation.edit(mw_mod_drops::DROPS_ID) else {
            return false;
        };
        state
            .base
            .loose
            .drops_mut()
            .scatter(pos, id.0, count, max, 0.);
        true
    }
}
