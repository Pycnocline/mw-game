//! 测试场地：把玩家周围削平，结果不随出生点的地形变。

use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 玩家周围九格见方内脚下铺石头、头上六格清空。区块要先载入好。
pub fn flatten(g: &mut VoxelGame) {
    let feet = g.player().body.pos.floor().as_ivec3();
    let stone = g.registry().lookup("base:stone").unwrap();
    for x in -9..=9 {
        for z in -9..=9 {
            for y in (-1..6).rev() {
                let at = BlockPos::new(feet.x + x, feet.y + y, feet.z + z);
                g.set_block(at, if y < 0 { stone } else { AIR });
            }
        }
    }
}
