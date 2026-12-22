//! 图标挤出厚度：正反两面按行合并成条，不透明像素的外沿补一圈侧面。
//! 轮廓全是真实的几何边，多重采样能把它磨平。

use super::{push_box, Quad, FACES};

/// 图标铺开的边长，格。
pub const SLAB_SIZE: f32 = 0.5;
/// 厚度相对边长。
const THICK: f32 = 1. / 16.;
/// 透明度低于它的像素当成空的。
const SOLID: u8 = 128;

/// 手握在图标的哪里，图标坐标 0..1，(0,0) 是左下。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// 斜着画的长柄工具：握在左下的柄上。
    Handle,
    /// 别的东西：托在底边中间。
    Base,
}

impl Grip {
    /// 左上和右下两角几乎是空的、左下和右上有东西，就是斜着画的工具。
    pub fn of(px: &[u8], width: u32, height: u32) -> Self {
        let (w, h) = (width as usize, height as usize);
        if w < 2 || h < 2 || px.len() < w * h * 4 {
            return Self::Base;
        }
        // 某一角四分之一见方里不透明像素的比例。
        let filled = |left: bool, top: bool| {
            let (x0, y0) = (
                if left { 0 } else { w - w / 3 },
                if top { 0 } else { h - h / 3 },
            );
            let count = (y0..y0 + h / 3)
                .flat_map(|y| (x0..x0 + w / 3).map(move |x| (x, y)))
                .filter(|&(x, y)| px[(y * w + x) * 4 + 3] >= SOLID)
                .count();
            count as f32 / ((w / 3) * (h / 3)).max(1) as f32
        };
        let along = filled(true, false).min(filled(false, true));
        let across = filled(true, true).max(filled(false, false));
        if along > 0.1 && across < along * 0.6 {
            Self::Handle
        } else {
            Self::Base
        }
    }

    fn at(self) -> [f32; 2] {
        match self {
            Self::Handle => [0.2, 0.2],
            Self::Base => [0.5, 0.12],
        }
    }
}

/// `px` 是 `width × height` 的 RGBA。图标立在 Y-Z 平面上：向右是 +Z，向上是 +Y，厚度沿 X。
/// 所有面的 `image` 都是 0。
pub fn slab(px: &[u8], width: u32, height: u32, grip: Grip) -> Vec<Quad> {
    let (w, h) = (width as i32, height as i32);
    let mut out = Vec::new();
    if w == 0 || h == 0 || px.len() < (w * h * 4) as usize {
        return out;
    }
    let solid = |x: i32, y: i32| {
        x >= 0 && y >= 0 && x < w && y < h && px[((y * w + x) * 4 + 3) as usize] >= SOLID
    };
    let [gu, gv] = grip.at();
    let step = SLAB_SIZE / w.max(h) as f32;
    let half = SLAB_SIZE * THICK / 2.;
    // 像素矩形 [x0,x1)×[y0,y1) 在模型里的位置。
    let span = |x0: i32, x1: i32, y0: i32, y1: i32| {
        let z = |x: i32| x as f32 * step - gu * w as f32 * step;
        let y = |v: i32| (h - v) as f32 * step - gv * h as f32 * step;
        ([-half, y(y1), z(x0)], [half, y(y0), z(x1)])
    };
    let uv = |x0: i32, x1: i32, y0: i32, y1: i32| {
        [
            x0 as f32 / w as f32,
            y0 as f32 / h as f32,
            x1 as f32 / w as f32,
            y1 as f32 / h as f32,
        ]
    };
    let mut add = |min: [f32; 3], max: [f32; 3], rect: [f32; 4], face: usize| {
        let mut six = Vec::with_capacity(6);
        push_box(&mut six, min, max, [0; 6], [rect; 6]);
        let mut quad = six[face];
        // 正反两面：贴图的右手边总是 +Z，从背面看自然是镜像的。
        if face < 2 {
            quad.uv = quad.pos.map(|p| {
                let along = |i: usize| (p[i] - min[i]) / (max[i] - min[i]);
                let u = rect[0] + (rect[2] - rect[0]) * along(2);
                let v = rect[3] + (rect[1] - rect[3]) * along(1);
                [u, v]
            });
        }
        out.push(quad);
    };
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if !solid(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while solid(x, y) {
                x += 1;
            }
            let (min, max) = span(start, x, y, y + 1);
            add(min, max, uv(start, x, y, y + 1), 0);
            add(min, max, uv(start, x, y, y + 1), 1);
        }
    }
    // 侧面：邻居是空的才补。
    for y in 0..h {
        for x in 0..w {
            if !solid(x, y) {
                continue;
            }
            let (min, max) = span(x, x + 1, y, y + 1);
            let pixel = uv(x, x + 1, y, y + 1);
            for (dx, dy, axis, sign) in [
                (0, -1, 1, 1.),
                (0, 1, 1, -1.),
                (1, 0, 2, 1.),
                (-1, 0, 2, -1.),
            ] {
                if !solid(x + dx, y + dy) {
                    let face = FACES.iter().position(|f| f.0[axis] == sign).unwrap_or(0);
                    add(min, max, pixel, face);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(rows: &[&str]) -> Vec<u8> {
        let alpha = |c| if c == '#' { 255 } else { 0 };
        rows.iter()
            .flat_map(|r| r.chars())
            .flat_map(|c| [200, 100, 50, alpha(c)])
            .collect()
    }

    #[test]
    fn only_the_outline_gets_sides() {
        let quads = slab(&icon(&["##.", "##.", "..."]), 3, 3, Grip::Base);
        // 两行各一条正面一条背面，外沿八段。
        assert_eq!(quads.len(), 4 + 8);
        let mut n = [0; 3];
        for q in &quads {
            n[(0..3).find(|&i| q.normal[i] != 0.).unwrap()] += 1;
        }
        assert_eq!(n, [4, 4, 4]);
    }

    #[test]
    fn the_picture_reads_left_to_right_along_the_forward_axis() {
        let quads = slab(&icon(&["#.", "##"]), 2, 2, Grip::Handle);
        for q in quads.iter().filter(|q| q.normal[0] != 0.) {
            for (p, uv) in q.pos.iter().zip(q.uv) {
                let z = p[2] / SLAB_SIZE + 0.2;
                let y = p[1] / SLAB_SIZE + 0.2;
                assert!(
                    (uv[0] - z).abs() < 1e-5 && (uv[1] - (1. - y)).abs() < 1e-5,
                    "{p:?} {uv:?}"
                );
            }
        }
    }

    #[test]
    fn an_empty_or_short_picture_makes_nothing() {
        assert!(slab(&icon(&["..", ".."]), 2, 2, Grip::Base).is_empty());
        assert!(slab(&[1, 2, 3], 2, 2, Grip::Base).is_empty());
    }
}
