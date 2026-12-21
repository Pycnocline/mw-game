//! 把已探索的列画成像素：地势明暗、水深着色，没探索的地方是暗色。

use crate::cache::MapCache;
use crate::view::Viewport;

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

/// 渲染 `view` 范围内的地图。
pub fn render(cache: &MapCache, view: &Viewport) -> Image {
    let (w, h) = view.size;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for py in 0..h {
        for px in 0..w {
            let (wx, wz) = view.to_world(px as f32 + 0.5, py as f32 + 0.5);
            let (x, z) = (wx.floor() as i32, wz.floor() as i32);
            let rgb = match cache.get(x, z) {
                None => UNKNOWN,
                Some(col) => {
                    // 与西北侧邻居比高度，高处亮、低处暗。
                    let slope = cache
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
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}
