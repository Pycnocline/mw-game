//! 界面网格的跨帧沿用：图形按固定个数分段，整段相同就继续用上一帧的三角网格；
//! 每一段都相同时连上传也省掉。
//!
//! 比较只求便宜和稳妥：文字按“是不是同一份排版”判断，认不出来就当作变了。网格先看是不是同一份，
//! 不是再逐点比，因为每张图片（如小地图）每帧都会新建一个四顶点网格。
use egui::epaint::{ClippedPrimitive, ClippedShape, TessellationOptions};
use egui::Shape;
use std::sync::Arc;

/// 一段的图形个数。小了每段的固定开销占比高，大了一个数字变化就连累更多图形。
const SEGMENT: usize = 32;

/// 沿用的段不到三分之一时，比较和复制的开销超过省下的，接下来这么多帧整帧直接重做，
/// 然后再试一次。界面静下来后最多晚这么多帧开始沿用。
const REST: u32 = 14;

/// 图形之外影响网格与上传内容的条件。
#[derive(Clone, Copy, PartialEq)]
struct Setup {
    pixels_per_point: f32,
    size: [u32; 2],
    /// 字体图集长大后，字形的归一化坐标会变。
    atlas: [usize; 2],
    options: TessellationOptions,
}

/// 上一帧的图形和由它们得到的网格。
#[derive(Default)]
pub(crate) struct HudCache {
    setup: Option<Setup>,
    shapes: Vec<ClippedShape>,
    /// 每段在 `paint` 里占几个网格。
    counts: Vec<usize>,
    /// 还要直接重做几帧。
    rest: u32,
    pub paint: Vec<ClippedPrimitive>,
}

impl HudCache {
    /// 换上本帧的图形。返回 `true` 表示 `paint` 有变化，需要重新上传。
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        shapes: Vec<ClippedShape>,
        pixels_per_point: f32,
        size: [u32; 2],
    ) -> bool {
        if self.rest > 0 {
            self.rest -= 1;
            self.paint = ctx.tessellate(shapes, pixels_per_point);
            return true;
        }
        let setup = Setup {
            pixels_per_point,
            size,
            atlas: ctx.fonts(|f| f.font_image_size()),
            options: ctx.tessellation_options(|o| *o),
        };
        if self.setup != Some(setup) {
            // 旧网格全部作废。
            self.shapes.clear();
            self.counts.clear();
            self.paint.clear();
        }
        self.setup = Some(setup);
        let segments = shapes.len().div_ceil(SEGMENT);
        let kept = |i: usize, new: &[ClippedShape]| {
            let old = self.shapes.chunks(SEGMENT).nth(i);
            old.is_some_and(|old| same_list(old, new))
        };
        let kept: Vec<bool> = shapes
            .chunks(SEGMENT)
            .enumerate()
            .map(|(i, new)| kept(i, new))
            .collect();
        if segments == self.counts.len() && kept.iter().all(|k| *k) {
            return false;
        }
        let reused = kept.iter().filter(|k| **k).count();
        if !self.counts.is_empty() && reused * 3 < segments {
            self.rest = REST;
            self.setup = None;
            self.shapes.clear();
            self.counts.clear();
            self.paint = ctx.tessellate(shapes, pixels_per_point);
            return true;
        }
        let mut old = std::mem::take(&mut self.paint).into_iter();
        let old_counts = std::mem::take(&mut self.counts);
        for (i, new) in shapes.chunks(SEGMENT).enumerate() {
            let before = self.paint.len();
            let reused = old.by_ref().take(old_counts.get(i).copied().unwrap_or(0));
            if kept[i] {
                self.paint.extend(reused);
            } else {
                reused.for_each(drop);
                self.paint
                    .extend(ctx.tessellate(new.to_vec(), pixels_per_point));
            }
            self.counts.push(self.paint.len() - before);
        }
        self.shapes = shapes;
        true
    }
}

fn same_list(a: &[ClippedShape], b: &[ClippedShape]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.clip_rect == b.clip_rect && same(&a.shape, &b.shape))
}

fn same(a: &Shape, b: &Shape) -> bool {
    match (a, b) {
        (Shape::Text(a), Shape::Text(b)) => {
            Arc::ptr_eq(&a.galley, &b.galley)
                && a.pos == b.pos
                && a.underline == b.underline
                && a.fallback_color == b.fallback_color
                && a.override_text_color == b.override_text_color
                && a.opacity_factor == b.opacity_factor
                && a.angle == b.angle
        }
        (Shape::Mesh(a), Shape::Mesh(b)) => Arc::ptr_eq(a, b) || a == b,
        (Shape::Vec(a), Shape::Vec(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        // 回调自己往显卡写东西，每帧都要走一遍。
        (Shape::Callback(_), _) => false,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests;
