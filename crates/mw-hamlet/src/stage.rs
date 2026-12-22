//! 生成阶段：插在树之后，把地块整平并盖上房子。

use crate::{block_at, sites_in, Cell};
use mw_world::BlockId;
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::{access::SIZE, ChunkAccess, GenCtx, Stage, WorldGen};

/// 用到的方块名，顺序与 [`Cell`] 一致。
pub const BLOCKS: [&str; 9] = [
    "base:air",
    "base:grass",
    "base:dirt",
    "base:log",
    "base:planks",
    "base:cobble",
    "base:glass",
    "base:lantern",
    "base:water",
];

/// 小村的生成阶段。
pub struct HamletStage {
    blocks: [BlockId; BLOCKS.len()],
}

impl HamletStage {
    /// 按名字找方块；缺任何一种返回 `None`。空气固定是 0 号。
    pub fn new(lookup: impl Fn(&str) -> Option<BlockId>) -> Option<Self> {
        let mut blocks = [BlockId(0); BLOCKS.len()];
        for (slot, name) in blocks.iter_mut().zip(BLOCKS).skip(1) {
            *slot = lookup(name)?;
        }
        Some(Self { blocks })
    }

    fn id(&self, cell: Cell) -> BlockId {
        self.blocks[cell as usize]
    }
}

impl Stage for HamletStage {
    fn name(&self) -> &'static str {
        "hamlets"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let max = [ox + SIZE - 1, oz + SIZE - 1];
        for site in sites_in(ctx.seed, ctx.height, [ox, oz], max) {
            for y in oy.max(1)..oy + SIZE {
                for z in oz..oz + SIZE {
                    for x in ox..ox + SIZE {
                        if let Some(cell) = block_at(&site, x, y, z) {
                            chunk.set(x, y, z, self.id(cell));
                        }
                    }
                }
            }
        }
    }
}

/// 给默认预设的生成器接上小村；其他预设或缺方块时原样返回。
pub fn dress(
    mut gen: WorldGen,
    preset: &str,
    lookup: impl Fn(&str) -> Option<BlockId>,
) -> WorldGen {
    if preset == DEFAULT_PRESET {
        if let Some(stage) = HamletStage::new(lookup) {
            gen.insert_after("trees", Box::new(stage));
        }
    }
    gen
}
