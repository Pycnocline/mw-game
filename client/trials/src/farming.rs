//! 种地的场景：几畦引了水的地，背包里带锄头、堆肥和十三种种子。

use crate::scenes::{fill, stand};
use mw_play::VoxelGame;

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 三条水渠，两边各四格内都浇得到。
    for z in [-4, -11, -18] {
        fill(game, -8..=8, 0..=0, z..=z, "water")?;
    }
    // 几丛野浆果。
    for x in [3, 5, 7] {
        fill(game, x..=x, 1..=1, -2..=-2, "wild_berry_bush")?;
    }
    stand(game, 0, 0)
}
