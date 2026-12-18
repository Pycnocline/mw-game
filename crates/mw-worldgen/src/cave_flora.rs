//! 洞穴植物：地下空腔的地面上长苍白蘑菇、发光蕨和孢子球，给黑暗里一点光。
//!
//! 只看每一格自己和脚下一格，结果由种子和坐标决定，与区块边界和加载顺序无关。
//! 越深越多；孢子球只长在最深处。

use crate::access::{ChunkAccess, SIZE};
use crate::caves::CaveStage;
use crate::decor::Flora;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash3};

/// 只在这个高度以下长。
const TOP: i64 = 48;
/// 孢子球只在这个高度以下长。
const DEEP: i64 = 26;

/// 各植物的千分点（浅处，深处更多）：蘑菇、发光蕨、孢子球。
const PALE: u64 = 14;
const GLOW: u64 = 10;
const SPORE: u64 = 8;

#[derive(Default)]
pub struct CaveFloraStage {
    pub cave: CaveStage,
}

/// 掷到的植物。越深，总概率越高：每低 8 格多 50%。
fn pick(y: i64, roll: u64) -> Option<Flora> {
    let boost = 1000 + (TOP - y).max(0) as u64 * 1000 / 16;
    let scale = |p: u64| p * boost / 1000;
    let mut acc = scale(PALE);
    if roll < acc {
        return Some(Flora::ShroomPale);
    }
    acc += scale(GLOW);
    if roll < acc {
        return Some(Flora::GlowFern);
    }
    acc += if y < DEEP { scale(SPORE) } else { 0 };
    (roll < acc).then_some(Flora::SporeBulb)
}

impl Stage for CaveFloraStage {
    fn name(&self) -> &'static str {
        "cave-flora"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if oy >= TOP {
            return;
        }
        let (p, d) = (ctx.palette, &ctx.palette.decor);
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let top = ctx.height.surface(ctx.seed, x, z) - 4;
                for y in oy.max(3)..(oy + SIZE).min(TOP + 1) {
                    if y > top || chunk.get(x, y, z) != Some(p.air) {
                        continue;
                    }
                    let floor = chunk.get(x, y - 1, z);
                    if !floor.is_some_and(|b| p.is_rock(b)) || !self.cave.is_cave(ctx.seed, x, y, z)
                    {
                        continue;
                    }
                    let h = hash3(ctx.seed, 0xA01, x, y, z);
                    if let Some(f) = pick(y, below(h, 1000)) {
                        chunk.set(x, y, z, d.flora(f));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeper_is_denser_and_spores_stay_deep() {
        let count = |y: i64| (0..1000).filter(|&r| pick(y, r).is_some()).count();
        assert!(count(10) > count(40));
        assert!(count(47) > 0);
        assert!((0..1000).all(|r| pick(40, r) != Some(Flora::SporeBulb)));
        assert!((0..1000).any(|r| pick(10, r) == Some(Flora::SporeBulb)));
    }
}
