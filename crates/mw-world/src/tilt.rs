//! 倾斜的盒子：多盒子模型里的一个盒子可以绕水平轴转一个角度（挂墙的火把）。
//!
//! 倾斜只有“顶端往哪个水平方向倒、倒多少度”，加上转轴上的一点和转完后的平移，
//! 不是任意旋转。盒子先按原位置取贴图，所以贴图的裁切位置不随倾斜改变。
//! 碰撞与选中用倾斜后盒子的外包盒。全部是整数数据，由资源包加载器填入。

use crate::state::{Aabb, UNITS};

/// 最大倾斜角度。
pub const MAX_DEG: u8 = 60;

/// 一个盒子的倾斜。`deg` 为 0 且没有平移时等于不倾斜。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tilt {
    /// 顶端倒向的方向：0 北（-z）、1 东（+x）、2 南（+z）、3 西（-x）。
    pub dir: u8,
    /// 倾斜角度，单位度。
    pub deg: u8,
    /// 转轴经过的点，单位 1/32 格。
    pub pivot: [u8; 3],
    /// 转完之后整体平移，单位 1/32 格。
    pub shift: [i8; 3],
}

impl Tilt {
    /// 不倾斜。
    pub const NONE: Tilt = Tilt {
        dir: 0,
        deg: 0,
        pivot: [0; 3],
        shift: [0; 3],
    };

    /// 是否不倾斜，即角度为 0 且没有平移。
    pub fn is_none(&self) -> bool {
        self.deg == 0 && self.shift == [0; 3]
    }

    /// 检查参数范围；超出时返回说明原因的错误。
    pub fn validate(&self) -> Result<(), String> {
        let ok = self.dir < 4
            && self.deg <= MAX_DEG
            && self.pivot.iter().all(|&v| v <= UNITS)
            && self.shift.iter().all(|&v| v.unsigned_abs() <= UNITS);
        ok.then_some(())
            .ok_or_else(|| format!("倾斜参数不合法：{self:?}"))
    }

    fn lean(&self) -> (f32, f32) {
        match self.dir {
            0 => (0.0, -1.0),
            1 => (1.0, 0.0),
            2 => (0.0, 1.0),
            _ => (-1.0, 0.0),
        }
    }

    /// 把格内的点（单位 1/32 格）转到倾斜后的位置。
    pub fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        let (dx, dz) = self.lean();
        let pv = self.pivot.map(f32::from);
        let r = [p[0] - pv[0], p[1] - pv[1], p[2] - pv[2]];
        let along = r[0] * dx + r[2] * dz;
        let (s, c) = f32::from(self.deg).to_radians().sin_cos();
        let (along2, up2) = (along * c + r[1] * s, -along * s + r[1] * c);
        let sh = self.shift.map(f32::from);
        [
            pv[0] + r[0] + (along2 - along) * dx + sh[0],
            pv[1] + up2 + sh[1],
            pv[2] + r[2] + (along2 - along) * dz + sh[2],
        ]
    }

    /// 绕竖直轴顺时针转 `n` 个 90°（北→东），和 [`crate::PartsShape::rotated_y`] 同向。
    pub fn rotated_y(&self, n: u8) -> Tilt {
        let mut t = *self;
        for _ in 0..n % 4 {
            t.dir = (t.dir + 1) % 4;
            t.pivot = [UNITS - t.pivot[2], t.pivot[1], t.pivot[0]];
            t.shift = [t.shift[2].saturating_neg(), t.shift[1], t.shift[0]];
        }
        t
    }

    /// 倾斜后盒子的外包盒，夹在格内。
    pub fn bounds(&self, b: &Aabb) -> Aabb {
        if self.is_none() {
            return *b;
        }
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for i in 0..8 {
            let corner = [0, 1, 2].map(|k| {
                f32::from(if (i >> k) & 1 == 0 {
                    b.min[k]
                } else {
                    b.max[k]
                })
            });
            let q = self.apply(corner);
            for k in 0..3 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
            }
        }
        let clamp = |v: f32| v.clamp(0.0, f32::from(UNITS)) as u8;
        let min = lo.map(|v| clamp(v.floor()));
        let max = [0, 1, 2].map(|k| clamp(hi[k].ceil()).max(min[k] + 1));
        Aabb::new(min, max)
    }
}
