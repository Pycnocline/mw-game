//! 地下流体田的分布：实现 `mw_fluidfield::FieldMap`。
//!
//! 世界按 48 × 48 的田格划分，查询坐标先经两层低频噪声扭曲，田的边界因此不是规整的网格。
//! 每格的流体种类、初始储量和基础产率只由种子和田格坐标决定，与区块生成顺序无关。
//! 数值默认值写在 `docs/design/world/underground-fluids.md` 的“默认取值”一节。

use crate::hash::{below, hash2};
use crate::lattice::Layer;
use mw_fluidfield::{Field, FieldId, FieldMap};

/// 田格边长，方块。
pub const CELL: i64 = 48;
/// 扭曲的最大偏移，方块。田格边界在规整网格上下浮动不超过它。
pub const WARP: i64 = 10;

const WARP_X: Layer = Layer::new(0x464C_0001, 24, WARP);
const WARP_Z: Layer = Layer::new(0x464C_0002, 24, WARP);
const ROLL: u32 = 0x464C_0003;
const RATE: u32 = 0x464C_0004;
const DEPTH: u32 = 0x464C_0005;

/// 一种流体的出现权重（千分之几）与数值范围。
struct Kind {
    fluid: &'static str,
    permille: u64,
    /// 基础产率范围，毫升每周期，按 10 取整。
    rate: (u32, u32),
}

/// 按顺序累加权重；剩下的概率为空田。
const KINDS: [Kind; 3] = [
    Kind {
        fluid: "crude_oil",
        permille: 250,
        rate: (400, 1200),
    },
    Kind {
        fluid: "light_gas",
        permille: 120,
        rate: (600, 1600),
    },
    Kind {
        fluid: "water",
        permille: 80,
        rate: (800, 2000),
    },
];
/// 初始储量是基础产率的多少倍（单台设备大约能满产多少个周期的量级）。
const DEPTH_RANGE: (u32, u32) = (150, 600);

/// 由种子决定的流体田分布。
#[derive(Clone, Copy, Debug)]
pub struct LatticeFields {
    pub seed: i64,
}

impl LatticeFields {
    pub fn new(seed: i64) -> Self {
        LatticeFields { seed }
    }

    fn cell_of(&self, x: i64, z: i64) -> (i64, i64) {
        let wx = x + WARP_X.sample(self.seed, x, z);
        let wz = z + WARP_Z.sample(self.seed, x, z);
        (wx.div_euclid(CELL), wz.div_euclid(CELL))
    }

    fn field_of(&self, cx: i64, cz: i64) -> Option<Field> {
        let roll = below(hash2(self.seed, ROLL, cx, cz), 1000);
        let mut acc = 0;
        let kind = KINDS.iter().find(|k| {
            acc += k.permille;
            roll < acc
        })?;
        let (lo, hi) = kind.rate;
        let steps = u64::from((hi - lo) / 10) + 1;
        let rate = lo + 10 * below(hash2(self.seed, RATE, cx, cz), steps) as u32;
        let (dl, dh) = DEPTH_RANGE;
        let depth = dl + below(hash2(self.seed, DEPTH, cx, cz), u64::from(dh - dl) + 1) as u32;
        Some(Field {
            id: FieldId { x: cx, z: cz },
            fluid: kind.fluid.to_string(),
            reserve: rate * depth,
            rate,
        })
    }
}

impl FieldMap for LatticeFields {
    fn field_at(&self, x: i64, z: i64) -> Option<Field> {
        let (cx, cz) = self.cell_of(x, z);
        self.field_of(cx, cz)
    }

    /// 返回田格与矩形（四周各放宽 `WARP` 格）相交的所有非空田。放宽是保守的：
    /// 边界上可能多给一块只擦到边的田，不会漏掉真正覆盖到矩形的田。
    fn fields_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<Field> {
        let (a, b) = ((x0 - WARP).div_euclid(CELL), (x1 + WARP).div_euclid(CELL));
        let (c, d) = ((z0 - WARP).div_euclid(CELL), (z1 + WARP).div_euclid(CELL));
        let mut out = Vec::new();
        for cx in a..=b {
            for cz in c..=d {
                out.extend(self.field_of(cx, cz));
            }
        }
        out
    }
}
