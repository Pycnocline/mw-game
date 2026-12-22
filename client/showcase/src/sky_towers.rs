//! 双塔天桥：两座钢架塔架起四层台面的空中工厂与住处，塔内是升降台。
//!
//! 蓝图在 [`mw_play::sky_towers`]，格式同 [`crate::campus`] 的样板厂区。

use crate::campus;
use mw_play::sky_towers::DATA;
use mw_play::VoxelGame;
use mw_world::BlockPos;
use mw_worldgen::FLAT_SURFACE;

/// 塔身总高超出平时的竖直加载范围，进这个场景要把它放大到这么多区块，才能从地面看到塔顶。
pub const VIEW_CHUNKS: i32 = 21;

/// 把整座塔摆进超平坦世界，塔心在原点两侧。返回放下的方块数。
pub fn build(game: &mut VoxelGame) -> Result<usize, String> {
    let count = campus::place(game, &campus::parse(DATA)?)?;
    game.found_sky_towers(BlockPos::new(0, FLAT_SURFACE as _, 0));
    Ok(count)
}
