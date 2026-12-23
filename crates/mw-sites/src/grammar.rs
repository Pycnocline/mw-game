//! 引擎 B：纯整数参数化形状文法构建器。
//!
//! 所有几何算子仅使用 `i64` / `i128` 整数运算（零 `f32`/`f64`、零三角函数），
//! 与 [`crate::grammar_ops`] 共同构成 `Arch` / `Ring` / `Stair` 参数化几何与栅格化层。

pub use crate::grammar_ops::{
    arch_curve_y, arch_height, compile_all_pieces, isqrt_i64, rasterize_piece, ring_points,
    spiral_stair_steps,
};
use crate::ir::{Axis2, Piece};
use crate::metrics::Dir4;
use crate::palette::MatToken;
use mw_worldgen::hash::{below, hash3_versioned};

/// 屋顶形状样式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoofStyle {
    /// 双坡人字屋顶。
    Pitched(Axis2),
    /// 四坡攒尖屋顶。
    Hip,
    /// 阶梯圆顶。
    Dome,
    /// 平顶垛口。
    Battlement,
    /// 断裂残顶（按坐标散列制造自然缺口）。
    Fractured(i64),
}

/// 局部水平矩形范围 `[min_x..=max_x, min_z..=max_z]`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rect2 {
    /// 最小 X（含）。
    pub min_x: i16,
    /// 最小 Z（含）。
    pub min_z: i16,
    /// 最大 X（含）。
    pub max_x: i16,
    /// 最大 Z（含）。
    pub max_z: i16,
}

impl Rect2 {
    /// 构造水平矩形。
    pub const fn new(min_x: i16, min_z: i16, max_x: i16, max_z: i16) -> Self {
        Self {
            min_x,
            min_z,
            max_x,
            max_z,
        }
    }

    /// 向内收分 `(dx, dz)`，至少保留 1 格宽高。
    pub fn inset(self, dx: i16, dz: i16) -> Self {
        let (dx, dz) = (dx.max(0), dz.max(0));
        let cx = self.min_x.saturating_add(self.max_x) / 2;
        let cz = self.min_z.saturating_add(self.max_z) / 2;
        Self::new(
            self.min_x.saturating_add(dx).min(cx),
            self.min_z.saturating_add(dz).min(cz),
            self.max_x.saturating_sub(dx).max(cx),
            self.max_z.saturating_sub(dz).max(cz),
        )
    }

    /// 向外扩张 `(dx, dz)`。
    pub fn flare(self, dx: i16, dz: i16) -> Self {
        let (dx, dz) = (dx.max(0), dz.max(0));
        Self::new(
            self.min_x.saturating_sub(dx),
            self.min_z.saturating_sub(dz),
            self.max_x.saturating_add(dx),
            self.max_z.saturating_add(dz),
        )
    }
}

/// 面向 [`Piece`] IR 的链式参数化造型构建器。
#[derive(Clone, Debug, Default)]
pub struct ShapeGrammar {
    /// 当前截面范围。
    pub foot: Rect2,
    /// 当前顶部 Y 高度。
    pub y: i16,
    /// 已生成的紧凑原语列表。
    pub pieces: Vec<Piece>,
}

impl ShapeGrammar {
    /// 以底面矩形与起始高度创建构建器。
    pub fn new(foot: Rect2, y: i16) -> Self {
        Self {
            foot,
            y,
            pieces: Vec::new(),
        }
    }

    fn cub(&mut self, min: [i16; 3], max: [i16; 3], token: MatToken) {
        self.pieces.push(Piece::Cuboid {
            min,
            max,
            token,
            flags: 0,
        });
    }

    /// 垂直挤出楼层并在顶层插入腰线饰带。
    pub fn extrude_y(&mut self, h: i16, wall: MatToken, trim: MatToken) -> &mut Self {
        if h <= 0 {
            return self;
        }
        let (y0, y1, f) = (self.y, self.y.saturating_add(h - 1), self.foot);
        self.pieces.push(Piece::HollowBox {
            min: [f.min_x, y0, f.min_z],
            max: [f.max_x, y1, f.max_z],
            wall,
            air: true,
        });
        self.cub([f.min_x, y1, f.min_z], [f.max_x, y1, f.max_z], trim);
        self.y = y1.saturating_add(1);
        self
    }

    /// 收分截面。
    pub fn inset(&mut self, dx: i16, dz: i16) -> &mut Self {
        self.foot = self.foot.inset(dx, dz);
        self
    }

    /// 外扩截面。
    pub fn flare(&mut self, dx: i16, dz: i16) -> &mut Self {
        self.foot = self.foot.flare(dx, dz);
        self
    }

    /// 生成悬臂平台并逐级补齐底面牛腿托架，杜绝无支撑悬空块。
    pub fn cantilever(
        &mut self,
        dir: Dir4,
        overhang: u8,
        corbel_steps: u8,
        deck: MatToken,
        corbel: MatToken,
    ) -> &mut Self {
        let ov = i16::from(overhang.max(1));
        let steps = i16::from(corbel_steps.max(overhang).max(1));
        let (dy, f) = (self.y, self.foot);
        let band = |d: i16| match dir {
            Dir4::North => (f.min_x, f.min_z - d, f.max_x, f.min_z - 1),
            Dir4::South => (f.min_x, f.max_z + 1, f.max_x, f.max_z + d),
            Dir4::West => (f.min_x - d, f.min_z, f.min_x - 1, f.max_z),
            Dir4::East => (f.max_x + 1, f.min_z, f.max_x + d, f.max_z),
        };
        let (x0, z0, x1, z1) = band(ov);
        self.cub([x0, dy, z0], [x1, dy, z1], deck);
        for s in 1..=steps {
            let reach = ((i64::from(ov) * i64::from(steps - s)) / i64::from(steps)) as i16;
            if reach == 0 {
                break;
            }
            let (bx0, bz0, bx1, bz1) = band(reach);
            self.cub([bx0, dy - s, bz0], [bx1, dy - s, bz1], corbel);
        }
        self
    }

    /// 在四角生成斜收飞扶壁。
    pub fn buttress(&mut self, depth: u8, height: u8, taper: u8, token: MatToken) -> &mut Self {
        let (d0, h) = (i16::from(depth.max(1)), i16::from(height.max(1)));
        let (tap, f) = (i16::from(taper), self.foot);
        for row in 0..h {
            let d = (d0 - ((i64::from(row) * i64::from(tap)) / i64::from(h)) as i16).max(1);
            let y = self.y - h + row;
            for (cx, cz, sx, sz) in [
                (f.min_x, f.min_z, -1, -1),
                (f.max_x, f.min_z, 1, -1),
                (f.min_x, f.max_z, -1, 1),
                (f.max_x, f.max_z, 1, 1),
            ] {
                let (x0, x1) = (cx.min(cx + sx * d), cx.max(cx + sx * d));
                let (z0, z1) = (cz.min(cz + sz * d), cz.max(cz + sz * d));
                self.cub([x0, y, z0], [x1, y, z1], token);
            }
        }
        self
    }

    /// 按五种屋顶样式封顶。
    pub fn roof(&mut self, style: RoofStyle, token: MatToken) -> &mut Self {
        let (f, by) = (self.foot, self.y);
        match style {
            RoofStyle::Pitched(axis) => {
                let half = if axis == Axis2::X {
                    (f.max_z - f.min_z) / 2
                } else {
                    (f.max_x - f.min_x) / 2
                };
                for s in 0..=half {
                    let r = if axis == Axis2::X {
                        f.inset(0, s)
                    } else {
                        f.inset(s, 0)
                    };
                    self.cub(
                        [r.min_x, by + s, r.min_z],
                        [r.max_x, by + s, r.max_z],
                        token,
                    );
                }
            }
            RoofStyle::Hip => {
                for s in 0..=((f.max_x - f.min_x).min(f.max_z - f.min_z) / 2) {
                    let r = f.inset(s, s);
                    self.cub(
                        [r.min_x, by + s, r.min_z],
                        [r.max_x, by + s, r.max_z],
                        token,
                    );
                }
            }
            RoofStyle::Dome => {
                let r = ((f.max_x - f.min_x).min(f.max_z - f.min_z) / 2).max(1) as u8;
                let (cx, cz) = ((f.min_x + f.max_x) / 2, (f.min_z + f.max_z) / 2);
                for dy in 0..=i16::from(r) {
                    let r2 = i64::from(r) * i64::from(r) - i64::from(dy) * i64::from(dy);
                    let (lr, thickness) = if dy == i16::from(r) {
                        (0u8, 1u8)
                    } else {
                        (isqrt_i64(r2).max(1) as u8, 1u8)
                    };
                    self.pieces.push(Piece::Ring {
                        base: [cx, by + dy, cz],
                        radius: lr,
                        height: 1,
                        thickness,
                        token,
                    });
                }
            }
            RoofStyle::Battlement => {
                self.cub([f.min_x, by, f.min_z], [f.max_x, by, f.max_z], token);
                for z in f.min_z..=f.max_z {
                    for x in f.min_x..=f.max_x {
                        let edge = x == f.min_x || x == f.max_x || z == f.min_z || z == f.max_z;
                        if edge && (x + z).rem_euclid(2) == 0 {
                            self.cub([x, by + 1, z], [x, by + 1, z], token);
                        }
                    }
                }
            }
            RoofStyle::Fractured(seed) => {
                for s in 0..=((f.max_x - f.min_x).min(f.max_z - f.min_z) / 2) {
                    let r = f.inset(s, s);
                    for z in r.min_z..=r.max_z {
                        for x in r.min_x..=r.max_x {
                            let h = hash3_versioned(
                                1,
                                seed,
                                0x5246,
                                i64::from(x),
                                i64::from(s),
                                i64::from(z),
                            );
                            if below(h, 10) >= 3 + (s as u64 % 3) {
                                self.cub([x, by + s, z], [x, by + s, z], token);
                            }
                        }
                    }
                }
            }
        }
        self
    }

    /// 结束造型并返回全部原语。
    pub fn finish(self) -> Vec<Piece> {
        self.pieces
    }
}
