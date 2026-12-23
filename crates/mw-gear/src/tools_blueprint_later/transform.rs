//! 蓝图变换：90 度旋转、左右翻转、整体平移，机器朝向同步换算。

use super::model::Blueprint;
use mw_coord::Coord;

/// 变换：先左右翻转，再绕竖轴顺时针旋转，最后平移。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Transform {
    /// 顺时针 90 度的次数，按 4 取模。
    pub quarter_turns: u8,
    /// 是否沿 x 轴左右翻转。
    pub mirror: bool,
    /// 整体平移（放置原点）。
    pub offset: [Coord; 3],
}

/// 落到世界里的一格。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// 世界位置。
    pub pos: [Coord; 3],
    /// 方块 id。
    pub block: String,
    /// 换算后的朝向。
    pub facing: u8,
    /// 在蓝图内的层号（0 为最底层）。
    pub layer: u32,
}

impl Transform {
    /// 变换后的尺寸：奇数次旋转交换 x 与 z。
    pub fn out_size(&self, size: [u32; 3]) -> [u32; 3] {
        if self.quarter_turns % 2 == 1 {
            [size[2], size[1], size[0]]
        } else {
            size
        }
    }

    /// 蓝图内局部坐标与朝向换算到（未平移的）新局部坐标与朝向。
    pub fn map_local(&self, size: [u32; 3], p: [u32; 3], facing: u8) -> ([u32; 3], u8) {
        let (mut x, y, mut z) = (p[0], p[1], p[2]);
        let (mut sx, mut sz) = (size[0], size[2]);
        let mut f = facing % 4;
        if self.mirror {
            x = sx - 1 - x;
            f = match f {
                1 => 3,
                3 => 1,
                other => other,
            };
        }
        for _ in 0..self.quarter_turns % 4 {
            (x, z) = (sz - 1 - z, x);
            (sx, sz) = (sz, sx);
            f = (f + 1) % 4;
        }
        ([x, y, z], f)
    }

    /// 把蓝图展开成世界里的格列表，空格跳过。
    pub fn place(&self, bp: &Blueprint) -> Vec<Placed> {
        let mut out = Vec::new();
        for y in 0..bp.size[1] {
            for z in 0..bp.size[2] {
                for x in 0..bp.size[0] {
                    let Some(block) = bp.block_at([x, y, z]) else {
                        continue;
                    };
                    let i = bp.index([x, y, z]).expect("在范围内");
                    let (l, facing) = self.map_local(bp.size, [x, y, z], bp.facings[i]);
                    out.push(Placed {
                        pos: [
                            self.offset[0] + l[0] as Coord,
                            self.offset[1] + l[1] as Coord,
                            self.offset[2] + l[2] as Coord,
                        ],
                        block: block.to_owned(),
                        facing,
                        layer: y,
                    });
                }
            }
        }
        out
    }
}
