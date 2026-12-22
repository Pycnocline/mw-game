//! 双塔天桥：两座钢架塔架起四层台面的空中工厂与住处，塔内是升降台。
//!
//! 造型数据由 `tools/gen_sky_towers.py` 生成，格式同 [`crate::campus`] 的样板厂区。

use crate::campus;
use mw_play::VoxelGame;

const DATA: &str = include_str!("../data/megastructure/sky_towers.txt");

/// 塔身总高超出平时的竖直加载范围，进这个场景要把它放大到这么多区块，才能从地面看到塔顶。
pub const VIEW_CHUNKS: i32 = 21;

/// 把整座塔摆进超平坦世界，塔心在原点两侧。返回放下的方块数。
pub fn build(game: &mut VoxelGame) -> Result<usize, String> {
    campus::place(game, &campus::parse(DATA)?)
}
