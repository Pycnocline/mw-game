//! 建载具网格时看到的方块和亮度。
use mw_motion::Pose;
use mw_space_store::Space;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Light, Registry, World, AIR,
};

/// 头顶有遮挡的格子，天光少几级。
const SHADE: u8 = 5;

/// 建网格时看到的载具：会转的部件另外画，这里当作空气；亮度取载具所在的地方。
pub(super) struct Shell<'a> {
    pub space: &'a Space,
    pub registry: &'a Registry,
    pub hidden: &'a [BlockId],
    pub light: Light,
    pub top: i32,
}

impl Shell<'_> {
    fn covered(&self, p: BlockPos) -> bool {
        (p.y + 1..=self.top).any(|y| {
            let above = self.space.get(BlockPos::new(p.x, y, p.z));
            above != AIR && self.registry.is_opaque(above)
        })
    }
}

impl BlockAccess for Shell<'_> {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        let id = self.space.get(p);
        Some(if self.hidden.contains(&id) { AIR } else { id })
    }

    fn light(&self, p: BlockPos) -> Light {
        let sky = if self.covered(p) {
            self.light.sky.saturating_sub(SHADE)
        } else {
            self.light.sky
        };
        Light {
            sky,
            block: self.light.block,
        }
    }

    fn chunk_ref(&self, c: ChunkPos) -> Option<&Chunk> {
        let chunk = self.space.chunk_ref(c)?;
        let whole = !chunk.present().any(|id| self.hidden.contains(&id));
        whole.then_some(chunk)
    }

    fn is_uniform_air(&self, c: ChunkPos) -> bool {
        self.space.is_uniform_air(c)
    }
}

/// 载具周围有多亮：中心和顶上两处取亮的。
pub(super) fn around(
    world: &World,
    registry: &Registry,
    pose: &Pose,
    (lo, hi): ([i32; 3], [i32; 3]),
) -> Light {
    let mid = |i: usize| f64::from(lo[i] + hi[i] + 1) / 2.0;
    let at = |y: f64| {
        let p = pose
            .point_out([mid(0), y, mid(2)])
            .map(|v| v.floor() as i32);
        world.light_or_sky(BlockPos::new(p[0], p[1], p[2]), registry)
    };
    let (a, b) = (at(mid(1)), at(f64::from(hi[1]) + 1.5));
    Light {
        sky: a.sky.max(b.sky),
        block: a.block.max(b.block),
    }
}
