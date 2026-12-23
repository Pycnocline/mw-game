//! 跟着中心走的地图：一个像素一列。平移时沿用旧像素，只画新露出的边；列有改动时只重画受影响的像素。

use crate::cache::MapCache;
use crate::render::{Image, Painter};
use crate::view::Viewport;
use mw_coord::Coord;
use std::ops::Range;

/// 边走边更新的地图图像，内容等于在同一位置用 [`crate::render()`] 整张重画。
///
/// 只有左上角的列由中心坐标取整得到，其余像素从它起逐列递增。`render` 则逐像素取整，
/// 所以 `f32` 精度不够时（坐标约 838 万以外，或小数部分离半格只差一个最小刻度）它可能
/// 重复或跳过一列，两者会有差别。
///
/// 它不监视缓存：[`MapCache::refresh`] 报出的列要交给 [`Self::patch`]，换了一份缓存要调
/// [`Self::invalidate`]。
#[derive(Clone, Debug)]
pub struct FollowMap {
    image: Image,
    /// 左上角像素对应的列；没有可沿用的图像时为 `None`。
    origin: Option<(Coord, Coord)>,
    /// 图像在上次 [`Self::follow`] 交出之后又变过。
    fresh: bool,
    /// 上次 [`Self::patch`] 之后又画过。
    drawn: bool,
}

impl FollowMap {
    /// 像素尺寸为 `size`（宽, 高）的地图。
    pub fn new(size: (u32, u32)) -> Self {
        Self {
            image: Image {
                width: size.0,
                height: size.1,
                rgba: vec![0; size.0 as usize * size.1 as usize * 4],
            },
            origin: None,
            fresh: false,
            drawn: false,
        }
    }

    /// 旧图像作废，下次 [`Self::follow`] 整张重画。
    pub fn invalidate(&mut self) {
        self.origin = None;
    }

    /// `cache` 里 `changed` 这些列变了：重画它们，以及明暗受它们影响的东南侧邻居。
    /// 上次改动之后一直没画过，说明地图没在显示：不再逐次补，留到下次整张重画。
    pub fn patch(&mut self, cache: &MapCache, changed: &[(Coord, Coord)]) {
        let Some(origin) = self.origin else {
            return;
        };
        if changed.is_empty() {
            return;
        }
        if !std::mem::take(&mut self.drawn) {
            return self.invalidate();
        }
        let mut painter = Painter::new(cache);
        for &(x, z) in changed {
            for (x, z) in [(x, z), (x + 1, z + 1)] {
                let (px, py) = (x as i64 - origin.0 as i64, z as i64 - origin.1 as i64);
                let inside = (0..self.image.width as i64).contains(&px)
                    && (0..self.image.height as i64).contains(&py);
                if !inside {
                    continue;
                }
                let at = (py as usize * self.image.width as usize + px as usize) * 4;
                let new = painter.pixel(x, z);
                let old = &mut self.image.rgba[at..at + 4];
                if *old != new {
                    old.copy_from_slice(&new);
                    self.fresh = true;
                }
            }
        }
    }

    /// 把地图中心移到世界坐标 `center`。图像与上次交出的不同时返回它，相同则返回 `None`。
    pub fn follow(&mut self, cache: &MapCache, center: (f32, f32)) -> Option<&Image> {
        let size = (self.image.width, self.image.height);
        let corner = Viewport::new(center, 1.0, size).to_world(0.5, 0.5);
        let new = (corner.0.floor() as Coord, corner.1.floor() as Coord);
        let old = self.origin.replace(new);
        self.drawn = true;
        if old != Some(new) {
            self.slide(cache, old, new);
            self.fresh = true;
        }
        std::mem::take(&mut self.fresh).then_some(&self.image)
    }

    /// 左上角从 `old` 挪到 `new`：搬动还看得见的像素，其余重画。
    fn slide(&mut self, cache: &MapCache, old: Option<(Coord, Coord)>, new: (Coord, Coord)) {
        let (w, h) = (self.image.width as usize, self.image.height as usize);
        let kept = old.and_then(|old| {
            let x = overlap(new.0 as i64 - old.0 as i64, w)?;
            let y = overlap(new.1 as i64 - old.1 as i64, h)?;
            Some((x, y))
        });
        let mut painter = Painter::new(cache);
        let Some(((from_x, xs), (from_y, ys))) = kept else {
            return self.paint(&mut painter, new, 0..w, 0..h);
        };
        // 行的先后要保证还没搬的行不被盖掉。
        let rows = ys.len();
        for i in 0..rows {
            let i = if from_y >= ys.start { i } else { rows - 1 - i };
            let from = ((from_y + i) * w + from_x) * 4;
            let to = ((ys.start + i) * w + xs.start) * 4;
            self.image.rgba.copy_within(from..from + xs.len() * 4, to);
        }
        self.paint(&mut painter, new, 0..w, 0..ys.start);
        self.paint(&mut painter, new, 0..w, ys.end..h);
        self.paint(&mut painter, new, 0..xs.start, ys.clone());
        self.paint(&mut painter, new, xs.end..w, ys);
    }

    fn paint(
        &mut self,
        painter: &mut Painter,
        origin: (Coord, Coord),
        xs: Range<usize>,
        ys: Range<usize>,
    ) {
        for py in ys {
            for px in xs.clone() {
                let at = (py * self.image.width as usize + px) * 4;
                let pixel = painter.pixel(origin.0 + px as Coord, origin.1 + py as Coord);
                self.image.rgba[at..at + 4].copy_from_slice(&pixel);
            }
        }
    }
}

/// 一个方向上平移 `by` 之后还能沿用的部分：旧图里的起点，和它在新图里占的范围。
fn overlap(by: i64, len: usize) -> Option<(usize, Range<usize>)> {
    let shift = usize::try_from(by.unsigned_abs()).ok()?;
    let kept = len.checked_sub(shift).filter(|k| *k > 0)?;
    Some(if by >= 0 {
        (shift, 0..kept)
    } else {
        (0, shift..len)
    })
}
