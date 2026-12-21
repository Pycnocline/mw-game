//! 万台工厂的互联电网：每排机器旁铺一条沿排的母线，西端一条主干把各排母线连成一张网。
//! 机器和发电机贴着母线接入，整片工厂共用同一张电网，而不是每个模块各接一小段线。

use crate::ctx::{put, wait_loaded};
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos};

/// 母线紧贴机器排的 +z 侧。
pub const BUS_DZ: i32 = 1;

/// 在 `z` 排旁铺 `x0..=x1` 的母线。
pub fn bus(
    game: &mut VoxelGame,
    cable: BlockId,
    y: i32,
    z: i32,
    xs: std::ops::RangeInclusive<i32>,
) -> Result<(), String> {
    for x in xs {
        put(game, BlockPos::new(x, y, z + BUS_DZ), cable)?;
    }
    Ok(())
}

/// 西端主干：把 `z` 排的母线接到上一排（`z - pitch`）的母线，第一排只接自己。
pub fn trunk(
    game: &mut VoxelGame,
    cable: BlockId,
    x: i32,
    y: i32,
    z: i32,
    pitch: i32,
) -> Result<(), String> {
    let from = if z == 0 {
        z + BUS_DZ
    } else {
        z - pitch + BUS_DZ
    };
    for zz in from..=z + BUS_DZ {
        let at = BlockPos::new(x, y, zz);
        wait_loaded(game, at)?;
        put(game, at, cable)?;
    }
    Ok(())
}

/// 铺一个模块宽度的母线；每排第一个模块先接主干。`row` 为 `(x, 宽度, z)`，
/// `grid` 为 `(工厂西端 x, 高度, 行距)`。
pub fn lay(
    game: &mut VoxelGame,
    cable: BlockId,
    row: (i32, i32, i32),
    grid: (i32, i32, i32),
) -> Result<(), String> {
    let ((x, width, z), (west, y, pitch)) = (row, grid);
    if x == west {
        trunk(game, cable, west - 1, y, z, pitch)?;
    }
    bus(game, cable, y, z, x..=x + width)
}
