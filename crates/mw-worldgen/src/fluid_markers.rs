//! 流体田的地表标记：轻质气体田冒气孔，水田出泉眼。
//!
//! 标记只是提示，不掉落、不是资源，挖掉也不影响田。原油没有地表标记，必须靠勘测发现
//! （已确认的决定：地表泄漏口只给低价值气体或水）。每块田在自己的田格里按种子选
//! 一到两列；列的流体田必须正是这块田（田界经过扭曲，落到邻田的候选就放弃），
//! 且是干地、地表上方是空气。结果只由种子和田格坐标决定，与区块生成顺序无关。

use crate::access::{ChunkAccess, SIZE};
use crate::fluids::{CELL, WARP};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2};
use crate::palette::{Adder, BlockId, Kind, Shape};
use crate::terrain::SEA_LEVEL;
use mw_fluidfield::FieldMap;
use mw_world::Registry;

const PURPOSE: u32 = 0x464C_0010;

/// 地表标记方块。
#[derive(Clone, Copy, Debug)]
pub struct Markers {
    pub gas_vent: BlockId,
    pub spring: BlockId,
}

impl Markers {
    pub(crate) fn register(reg: &mut Registry, adder: &mut Adder) -> Result<Markers, String> {
        let kind = Kind {
            shape: Shape::Plant,
            break_ms: 0,
            sway: false,
            light: None,
            top_bottom: false,
        };
        Ok(Markers {
            gas_vent: adder.add(reg, "gas_vent", kind)?,
            spring: adder.add(reg, "spring", kind)?,
        })
    }
}

/// 每块田的候选标记列：第一列必有，第二列三分之一的田才有。
fn candidates(seed: i64, cx: i64, cz: i64) -> impl Iterator<Item = (i64, i64)> {
    let n = if below(hash2(seed, PURPOSE, cx, cz), 3) == 0 {
        2
    } else {
        1
    };
    (0..n).map(move |i| {
        let h = hash2(seed, PURPOSE + 1 + i as u32, cx, cz);
        (
            cx * CELL + below(h, CELL as u64) as i64,
            cz * CELL + below(h.rotate_left(32), CELL as u64) as i64,
        )
    })
}

pub struct FluidMarkerStage;

impl Stage for FluidMarkerStage {
    fn name(&self) -> &'static str {
        "fluid-markers"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let m = &ctx.palette.markers;
        let fields = crate::fluids::LatticeFields::new(ctx.seed);
        let range = |o: i64| {
            (
                (o - WARP).div_euclid(CELL),
                (o + SIZE + WARP).div_euclid(CELL),
            )
        };
        let ((x0, x1), (z0, z1)) = (range(ox), range(oz));
        for cx in x0..=x1 {
            for cz in z0..=z1 {
                for (x, z) in candidates(ctx.seed, cx, cz) {
                    if !(ox..ox + SIZE).contains(&x) || !(oz..oz + SIZE).contains(&z) {
                        continue;
                    }
                    let Some(f) = fields
                        .field_at(x, z)
                        .filter(|f| f.id.x == cx && f.id.z == cz)
                    else {
                        continue;
                    };
                    let block = match f.fluid.as_str() {
                        "light_gas" => m.gas_vent,
                        "water" => m.spring,
                        _ => continue,
                    };
                    let h = ctx.height.surface(ctx.seed, x, z);
                    let (top, _) = ctx.climate.biome(ctx.seed, x, z).ground(ctx.palette);
                    if h <= SEA_LEVEL + 1
                        || !(oy..oy + SIZE).contains(&(h + 1))
                        || chunk.get(x, h, z) != Some(top)
                        || chunk.get(x, h + 1, z) != Some(ctx.palette.air)
                    {
                        continue;
                    }
                    chunk.set(x, h + 1, z, block);
                }
            }
        }
    }
}
