//! What actors look like: the play layer picks a tile and light, the renderer draws.
//!
//! Every actor is a plain box model (see `mw_scene::voxel::actor_mesh`) painted
//! with one block's tile; no GPU type reaches the game logic.

use crate::game::VoxelGame;
use mw_scene::voxel::actor_mesh::ActorDraw;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_world::{BlockAccess, BlockPos};

/// Block whose first face paints actors when the pack has it.
const ACTOR_BLOCK: &str = "base:clay";
/// 眼睛用的方块贴图：亮色晶体，在任何身体颜色上都醒目。
const ACTOR_EYE_BLOCK: &str = "base:vault_crystal_block";

impl VoxelGame {
    /// Interpolated actors (`FrameOutput::actors`) as drawable instances with
    /// the resident tile and the light at their position.
    pub fn actor_draws(&self, actors: &[ActorRenderInstance]) -> Vec<ActorDraw> {
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        let default_tile = blocks.get(ACTOR_BLOCK).map_or(0, |t| t[0]);
        let world = self.dim.streamer.world();
        actors
            .iter()
            .map(|a| {
                let tile = self
                    .dim
                    .actors
                    .tile_block(&a.kind_name)
                    .and_then(|name| blocks.get(name))
                    .map_or(default_tile, |t| t[0]);
                let eye_tile = blocks.get(ACTOR_EYE_BLOCK).map_or(tile, |t| t[0]);
                let at = BlockPos::new(
                    a.pos[0].floor() as i32,
                    (a.pos[1] + a.height * 0.5).floor() as i32,
                    a.pos[2].floor() as i32,
                );
                let light = world.light(at);
                ActorDraw {
                    actor: a.clone(),
                    tile,
                    eye_tile,
                    block_light: light.block * 17,
                    sky_light: light.sky * 17,
                }
            })
            .collect()
    }
}
