//! 把已探索的列画成像素：地势明暗、水深着色，没探索的地方是暗色。

use crate::cache::{MapCache, Reader};
use crate::view::Viewport;
use mw_coord::Coord;

/// RGBA8 图像，行优先。
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// 图像宽度（像素）。
    pub width: u32,
    /// 图像高度（像素）。
    pub height: u32,
    /// 按行排列的 RGBA 像素。
    pub rgba: Vec<u8>,
}

const UNKNOWN: [u8; 3] = [20, 24, 30];
const DEEP: [f32; 3] = [20.0, 48.0, 120.0];

fn shade(c: [u8; 3], k: f32) -> [u8; 3] {
    c.map(|v| (v as f32 * k).clamp(0.0, 255.0) as u8)
}

fn mix(a: [u8; 3], b: [f32; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f32 * (1.0 - t) + b[i] * t) as u8)
}

/// 逐列上色。相邻的列连着问时很快。
pub(crate) struct Painter<'a> {
    here: Reader<'a>,
    /// 西北侧邻居另用一个游标，跨区域边界时两边不来回换。
    north_west: Reader<'a>,
}

impl<'a> Painter<'a> {
    pub fn new(cache: &'a MapCache) -> Self {
        Self {
            here: cache.reader(),
            north_west: cache.reader(),
        }
    }

    /// 列 `(x, z)` 的像素。只取决于这一列和西北侧的 `(x - 1, z - 1)`。
    pub fn pixel(&mut self, x: Coord, z: Coord) -> [u8; 4] {
        let rgb = match self.here.get(x, z) {
            None => UNKNOWN,
            Some(col) => {
                // 与西北侧邻居比高度，高处亮、低处暗。
                let slope = self
                    .north_west
                    .get(x - 1, z - 1)
                    .map_or(0, |n| (col.height - n.height).clamp(-4, 4));
                let lit = shade(col.color, 1.0 + slope as f32 * 0.07);
                if col.water > 0 {
                    mix(lit, DEEP, 0.35 + 0.5 * (col.water.min(12) as f32 / 12.0))
                } else {
                    lit
                }
            }
        };
        [rgb[0], rgb[1], rgb[2], 255]
    }
}

/// 渲染 `view` 范围内的地图。
pub fn render(cache: &MapCache, view: &Viewport) -> Image {
    let (w, h) = view.size;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let mut painter = Painter::new(cache);
    for py in 0..h {
        for px in 0..w {
            let (wx, wz) = view.to_world(px as f32 + 0.5, py as f32 + 0.5);
            rgba.extend_from_slice(&painter.pixel(wx.floor() as Coord, wz.floor() as Coord));
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}
