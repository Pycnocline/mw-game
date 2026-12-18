//! 洞穴阶段：两个三维噪声场同时接近零时形成细长隧道，另有深处的大空腔和很深的裂谷。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::lattice::Layer;

/// 裂谷只在门控噪声高于此值的地方出现，约占半数面积。
const RAVINE_GATE: i64 = 0;

#[derive(Clone, Debug)]
pub struct CaveStage {
    pub tunnel_a: Layer,
    pub tunnel_b: Layer,
    pub cavern: Layer,
    pub tunnel_width: i64,
    /// 裂谷：二维噪声零线附近的一条窄缝，只在 `ravine_gate` 高的区域出现。
    pub ravine: Layer,
    pub ravine_gate: Layer,
    pub ravine_floor: Layer,
}

impl Default for CaveStage {
    fn default() -> Self {
        CaveStage {
            tunnel_a: Layer::new(0x401, 24, 100),
            tunnel_b: Layer::new(0x402, 24, 100),
            cavern: Layer::new(0x403, 40, 100),
            tunnel_width: 12,
            ravine: Layer::new(0x404, 80, 100),
            ravine_gate: Layer::new(0x405, 200, 100),
            ravine_floor: Layer::new(0x406, 48, 100),
        }
    }
}

impl CaveStage {
    pub fn is_cave(&self, seed: i64, x: i64, y: i64, z: i64) -> bool {
        let w = self.tunnel_width;
        let tunnel = self.tunnel_a.sample3(seed, x, y, z).abs() < w
            && self.tunnel_b.sample3(seed, x, y, z).abs() < w;
        tunnel
            || (y < 40 && self.cavern.sample3(seed, x, y, z) > 72)
            || self.is_ravine(seed, x, y, z)
    }

    /// 裂谷：谷底在 12 到 22 格之间起伏，往上越来越宽，最宽约 6 格。
    pub fn is_ravine(&self, seed: i64, x: i64, y: i64, z: i64) -> bool {
        if self.ravine_gate.sample(seed, x, z) <= RAVINE_GATE {
            return false;
        }
        let bottom = 12 + (self.ravine_floor.sample(seed, x, z) + 100) / 20;
        if y < bottom {
            return false;
        }
        let width = 2 + (y - bottom).min(30) * 4 / 30;
        self.ravine.sample(seed, x, z).abs() < width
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
