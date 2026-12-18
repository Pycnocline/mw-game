//! 洞穴阶段：两个三维噪声场同时接近零时形成细长隧道，另有深处的大空腔。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::lattice::Layer;

#[derive(Clone, Debug)]
pub struct CaveStage {
    pub tunnel_a: Layer,
    pub tunnel_b: Layer,
    pub cavern: Layer,
    pub tunnel_width: i64,
}

impl Default for CaveStage {
    fn default() -> Self {
        CaveStage {
            tunnel_a: Layer::new(0x401, 24, 100),
            tunnel_b: Layer::new(0x402, 24, 100),
            cavern: Layer::new(0x403, 40, 100),
            tunnel_width: 12,
        }
    }
}

impl CaveStage {
    pub fn is_cave(&self, seed: i64, x: i64, y: i64, z: i64) -> bool {
        let w = self.tunnel_width;
        let tunnel = self.tunnel_a.sample3(seed, x, y, z).abs() < w
            && self.tunnel_b.sample3(seed, x, y, z).abs() < w;
        tunnel || (y < 40 && self.cavern.sample3(seed, x, y, z) > 72)
    }
}

impl Stage for CaveStage {
    fn name(&self) -> &'static str {
        "caves"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                // 洞顶至少留 4 格，地表与河床保持完整。
                let top = ctx.height.surface(ctx.seed, x, z) - 4;
                for y in oy.max(2)..=top.min(oy + SIZE - 1) {
                    if self.is_cave(ctx.seed, x, y, z)
                        && chunk.get(x, y, z).is_some_and(|c| ctx.palette.is_rock(c))
                    {
                        chunk.set(x, y, z, ctx.palette.air);
                    }
                }
            }
        }
    }
}
