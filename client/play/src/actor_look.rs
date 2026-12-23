//! What actors look like: the play layer picks a tile and light, the renderer draws.
//!
//! Passive actors are plain box models (see `mw_scene::voxel::actor_mesh`) painted
//! with one block's tile; hostile mobs are blocky humanoids (`actor_humanoid`); no GPU type reaches the game logic.

use crate::game::VoxelGame;
use mw_scene::voxel::actor_humanoid::ActorSkin;
use mw_scene::voxel::actor_mesh::ActorDraw;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::creature::{CreatureSkin, Species};
use mw_world::BlockPos;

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
        let standing = actors.iter().map(|a| (a.clone(), self.strike_tip(a.id)));
        standing
            .chain(self.falling_actors())
            .map(|(a, tip)| {
                let a = &a;
                let hurt = self.actor_is_flashing(a.id);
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
                let light = world.light_or_sky(at, self.registry());
                let mut draw = ActorDraw {
                    actor: a.clone(),
                    skin: self.actor_skin(&a.kind_name),
                    anim: Default::default(),
                    creature: self.creature_skin(a),
                    tip,
                    tile,
                    eye_tile,
                    block_light: light.block * 17,
                    sky_light: light.sky * 17,
                };
                if hurt {
                    self.flash(&mut draw);
                }
                draw
            })
            .collect()
    }

    /// 挨打的那一瞬整只换成红色；内容包缺贴图时不换。
    fn flash(&self, draw: &mut ActorDraw) {
        let Some(red) = self.models.icon_id("base:creature_hurt") else {
            return;
        };
        let red = self.slots.slot(red);
        (draw.tile, draw.eye_tile) = (red, red);
        if let Some(creature) = &mut draw.creature {
            creature.tiles = [red; 6];
        }
        if let Some(skin) = &mut draw.skin {
            (skin.head, skin.torso) = ([red; 6], [red; 6]);
            (skin.arm, skin.leg) = (red, red);
            skin.cap = skin.cap.map(|_| [red; 3]);
        }
    }

    /// 有专门造型的种类；内容包缺贴图时退回盒子。
    fn creature_skin(&self, a: &ActorRenderInstance) -> Option<CreatureSkin> {
        let species = Species::of(&a.kind_name)?;
        let mut tiles = [0; 6];
        for (slot, name) in tiles.iter_mut().zip(species.tile_names()) {
            *slot = self.models.icon_id(&name).map(|id| self.slots.slot(id))?;
        }
        Some(CreatureSkin {
            species,
            tiles,
            down: self.actor_is_down(a.id),
        })
    }

    /// Humanoid skin of a hostile kind, from the pack's `mob_*` textures;
    /// `None` (plain box) for other kinds or a pack that lacks them.
    fn actor_skin(&self, kind: &str) -> Option<ActorSkin> {
        let slot = |name: &str| {
            self.models
                .icon_id(&format!("base:mob_{name}"))
                .map(|id| self.slots.slot(id))
        };
        match kind {
            crate::village::VILLAGER_KIND => {
                let side = slot("villager_head")?;
                let hat = [slot("villager_hat_front")?, slot("villager_hat_top")?];
                let torso_side = slot("villager_torso_side")?;
                Some(ActorSkin {
                    head: [side, side, side, side, slot("villager_face")?, side],
                    cap: Some([hat[0], hat[0], hat[1]]),
                    torso: [
                        torso_side,
                        torso_side,
                        torso_side,
                        torso_side,
                        slot("villager_torso_front")?,
                        torso_side,
                    ],
                    arm: slot("villager_arm")?,
                    leg: slot("villager_leg")?,
                    arm_pitch: [0.0, 0.0],
                })
            }
            "base:mob_wanderer" => {
                let (side, back) = (slot("walker_head_side")?, slot("walker_head_back")?);
                let torso_side = slot("walker_torso_side")?;
                Some(ActorSkin {
                    head: [
                        side,
                        side,
                        slot("walker_head_bottom")?,
                        slot("walker_head_bottom")?,
                        slot("walker_face")?,
                        back,
                    ],
                    cap: Some([slot("cap_front")?, slot("cap_side")?, slot("cap_top")?]),
                    torso: [
                        torso_side,
                        torso_side,
                        torso_side,
                        torso_side,
                        slot("walker_torso_front")?,
                        slot("walker_torso_back")?,
                    ],
                    arm: slot("walker_arm")?,
                    leg: slot("walker_leg")?,
                    arm_pitch: [-1.35, -1.45],
                })
            }
            "base:mob_wanderer_ranged" => {
                let side = slot("archer_head_side")?;
                let torso_side = slot("archer_torso_side")?;
                Some(ActorSkin {
                    head: [side, side, side, side, slot("archer_face")?, side],
                    cap: None,
                    torso: [
                        torso_side,
                        torso_side,
                        torso_side,
                        torso_side,
                        slot("archer_torso_front")?,
                        torso_side,
                    ],
                    arm: slot("archer_arm")?,
                    leg: slot("archer_leg")?,
                    arm_pitch: [-1.2, -0.3],
                })
            }
            _ => None,
        }
    }
}
