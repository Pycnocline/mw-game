//! Extra drawing a pack gives to plain blocks: joined slopes, leaf clumps,
//! ground cover and two-block plants. Their sheets cover 2x2 blocks each.
use crate::voxel::models::Models;
use crate::voxel::resource::{parse_blocks, FaceLook, Render};
use mw_world::{BlockFinish, Cover, Tall};
use serde::Deserialize;

/// Texture names with this prefix mean "the leaf clump of the named block".
pub const BUSHY_PREFIX: &str = "bushy:";

/// Texture names with this prefix mean "the ground cover sheet of the named block".
pub const COVER_PREFIX: &str = "cover:";

/// Texture names with this prefix mean "the two-block sheet of the named plant".
pub const TALL_PREFIX: &str = "tall:";

/// Texture names with this prefix mean "the two-block grass that suits the named ground".
pub const HIGH_PREFIX: &str = "high:";

/// Every prefix above, see [`crate::voxel::resource::BlockLook::sheet`].
pub const SHEET_PREFIXES: [&str; 4] = [BUSHY_PREFIX, COVER_PREFIX, TALL_PREFIX, HIGH_PREFIX];

/// Ground cover of a block: a sheet of two grass strips and how much of the
/// ground carries it, 0 to 1.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct CoverLook {
    #[serde(flatten)]
    pub look: FaceLook,
    pub amount: f32,
    /// Two-block grass drawn on this ground, see [`TallLook::suits_ground`].
    pub high: Option<FaceLook>,
}

/// Sheet of a plant drawn two blocks high.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct TallLook {
    #[serde(flatten)]
    pub look: FaceLook,
    /// Takes the ground's `high` sheet where it has one.
    #[serde(default)]
    pub suits_ground: bool,
    /// Height of the highest ones in blocks, at most 2.
    #[serde(default = "two_blocks")]
    pub height: f32,
}

fn two_blocks() -> f32 {
    2.
}

/// Blossom of a flower: cell 0-15 of a 4x4 petal sheet, petal base at
/// `height` sixteenths of a block.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PetalLook {
    pub texture: String,
    pub cell: u8,
    pub height: u8,
}

impl PetalLook {
    /// The mesher's view of it, with the sheet's logical texture id.
    pub fn petals(&self, texture: u32) -> mw_world::Petals {
        mw_world::Petals {
            texture,
            cell: self.cell.min(15),
            height: self.height.clamp(1, 15),
        }
    }
}

impl Models {
    /// Reads which blocks of `blocks.json` are see-through, join slopes, grow leaf
    /// clumps, carry ground cover or stand two blocks high. Each such sheet
    /// gets a logical id whose name points back at the block, so the tile
    /// builder can apply the block's own tint.
    pub fn add_finishes(&mut self, blocks_json: &str) -> Result<(), String> {
        for (name, look) in parse_blocks(blocks_json)? {
            if look.render != Render::Opaque {
                self.see_through.push((name.clone(), look.render));
            }
            let mut sheet = |prefix: &str| self.intern(&format!("{prefix}{name}"));
            let bushy = look.bushy.map(|_| sheet(BUSHY_PREFIX));
            let tall = look.tall.map(|t| Tall {
                texture: sheet(TALL_PREFIX),
                suits_ground: t.suits_ground,
                height: (t.height.clamp(0., 2.) * 16.).round() as u8,
            });
            let cover = look.cover.map(|c| Cover {
                texture: sheet(COVER_PREFIX),
                amount: (c.amount.clamp(0., 1.) * 255.).round() as u8,
                high: c.high.map(|_| sheet(HIGH_PREFIX)),
            });
            let petals = look.petals.map(|p| p.petals(self.intern(&p.texture)));
            let finish = BlockFinish {
                joins_slope: look.joins_slope,
                bushy,
                petals,
                cover,
                tall,
            };
            if finish != BlockFinish::default() {
                self.finishes.push((name, finish));
            }
        }
        Ok(())
    }
}
