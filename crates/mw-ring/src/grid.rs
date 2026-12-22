//! 平地方格：绕圈归一，以及哪些格能盖、能挖。
use crate::map::Flat;
use crate::shape::{RingShape, Zone, SKIN_LAYERS};

/// 平地网格里的一格。`h = 0` 是紧贴地面上方的一层，`-1` 是最上面的地皮。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    /// 沿环格号。
    pub u: i32,
    /// 高度格号。
    pub h: i32,
    /// 绕截面格号。
    pub s: i32,
}

impl RingShape {
    /// 把绕过一圈的格号归到一圈以内。
    #[must_use]
    pub fn normalize(&self, c: Cell) -> Cell {
        Cell {
            u: wrap_cell(c.u, self.along()),
            h: c.h,
            s: wrap_cell(c.s, self.around()),
        }
    }

    /// 平地坐标所在的格，已归一。
    #[must_use]
    pub fn cell_at(&self, p: Flat) -> Cell {
        // 先归一再取整，避免坐标很大时超出整数范围。
        let p = self.delta(Flat::default(), p);
        self.normalize(Cell {
            u: p.u.floor() as i32,
            h: p.h.floor() as i32,
            s: p.s.floor() as i32,
        })
    }

    /// 能不能在这一格放或挖方块：整格落在甲板上，且不低于表皮。
    ///
    /// 高度上限由附着空间决定，这里不管。甲板宽度不是整数，跨在圆弧上的那一列算边缘。
    #[must_use]
    pub fn buildable(&self, c: Cell) -> bool {
        let s = self.normalize(c).s;
        let near = f64::from(s);
        // 分区在格内至多变一次，看格子两端即可；右端取格内最后一点，不碰下一格。
        let zone = self.zone(near);
        c.h >= -SKIN_LAYERS && zone != Zone::Rim && self.zone(near + 1.0 - 1e-9) == zone
    }

    /// 不在方块数据里、却一直实心的格子：表皮底下的骨架，以及圆弧边缘的地面。
    #[must_use]
    pub fn is_frame(&self, c: Cell) -> bool {
        let rim = || self.zone(f64::from(c.s) + 0.5) == Zone::Rim || !self.buildable(c);
        c.h < -SKIN_LAYERS || (c.h < 0 && rim())
    }
}

fn wrap_cell(a: i32, n: u32) -> i32 {
    // 余数小于 n，而 n 来自 i32 范围内的格号圈长，转换不会丢位。
    i64::from(a).rem_euclid(i64::from(n)) as i32
}
