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

/// Texture names `joined:<mask>:<block>` mean "the block's face with its frame opened on the edges
/// in `mask`" (bits: left, right, top, bottom).
pub const JOINED_PREFIX: &str = "joined:";

/// How framed blocks of one kind look side by side.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JoinLook {
    /// One line of frame between two blocks instead of two.
    Line,
    /// No frame between blocks, only around the whole pane.
    Sheet,
}

impl JoinLook {
    /// Edges left open where the neighbours in `mask` are the same block.
    fn opened(self, mask: usize) -> usize {
        match self {
            Self::Line => mask & 0b0101,
            Self::Sheet => mask,
        }
    }
}

/// Every sheet prefix above, see [`crate::voxel::resource::BlockLook::sheet`].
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
            let joins = look.joins.map(|join| mw_world::Joins {
                part: look.face(0).map_or(0, |f| self.intern(&f.texture)),
                tiles: std::array::from_fn(|m| {
                    self.intern(&format!("{JOINED_PREFIX}{}:{name}", join.opened(m)))
                }),
            });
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
                joins,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flower_reads_its_petals() {
        let json = r#"{"blocks":{"base:rose":{"model":"cross","render":"cutout","texture":"rose",
            "petals":{"texture":"petals_clump","cell":6,"height":10}}}}"#;
        let look = parse_blocks(json).unwrap()["base:rose"]
            .petals
            .clone()
            .unwrap();
        let petals = look.petals(9);
        assert_eq!((petals.texture, petals.cell, petals.height), (9, 6, 10));
        let wild = PetalLook {
            cell: 99,
            height: 200,
            ..look
        };
        let petals = wild.petals(9);
        assert_eq!((petals.cell, petals.height), (15, 15), "越界的值收回范围内");
    }

    #[test]
    fn a_line_stays_between_blocks_and_a_sheet_has_none() {
        assert_eq!(JoinLook::Sheet.opened(0b1111), 0b1111);
        // 左边和上边让给邻块画，两块之间只剩一条线。
        assert_eq!(JoinLook::Line.opened(0b1111), 0b0101);
        assert_eq!(JoinLook::Line.opened(0b1010), 0);
    }
}
