//! 重力方块的兜底：沙和砂砾下面是空气时，把悬空的那一格换成砂岩或石头。
//!
//! 洞穴会把沙层下面掏空。重力方块（见 `mw_world::gravity`）一旦被检查到就会落下，
//! 不兜底的话，玩家在洞顶附近挖一下，一大片沙就会塌下来。
//! 本阶段按区块自下而上处理，同一根悬空的沙柱只需换最下面一格。
//! 区块最底下一层的下方在另一个区块，这里看不到，不处理。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use mw_world::AIR;

pub struct SupportStage;

impl Stage for SupportStage {
    fn name(&self) -> &'static str {
        "support"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let p = ctx.palette;
        let (ox, oy, oz) = chunk.origin();
        let support_of = |b| {
            if b == p.sand || b == p.red_sand {
                Some(p.decor.sandstone)
            } else if b == p.gravel {
                Some(p.stone)
            } else {
                None
            }
        };
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                for y in oy + 1..oy + SIZE {
                    let Some(support) = chunk.get(x, y, z).and_then(support_of) else {
                        continue;
                    };
                    if chunk.get(x, y - 1, z) == Some(AIR) {
                        chunk.set(x, y, z, support);
                    }
                }
            }
        }
    }
}
