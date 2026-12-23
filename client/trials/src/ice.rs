//! 看冰的场景：从左到右是普通冰、浮冰、蓝冰，前排一格厚，后排三格厚，背后立着原木和火把，好看透不透。

use crate::scenes::{fill, stand};
use mw_play::VoxelGame;

const KINDS: [&str; 3] = ["ice", "pack_ice", "blue_ice"];

pub(crate) const GOODS: &[(&str, u32)] = &[("ice", 64), ("pack_ice", 64), ("blue_ice", 64)];

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    for (i, kind) in KINDS.iter().enumerate() {
        let x = i as i32 * 5 - 6;
        fill(game, x..=x + 2, 1..=2, -6..=-6, kind)?;
        fill(game, x..=x + 2, 1..=3, -13..=-11, kind)?;
        fill(game, x + 1..=x + 1, 1..=4, -15..=-15, "log")?;
        fill(game, x + 2..=x + 2, 1..=1, -8..=-8, "torch_floor")?;
    }
    stand(game, 0, 1)
}
