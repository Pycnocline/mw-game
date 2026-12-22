use egui::{Color32, FontId, Galley, LayerId, Painter, Rect, Shape, Vec2};
use mw_ui::draw::{DrawCmd, DrawList};
use std::sync::Arc;

use crate::icons::IconSource;
use crate::paint::paint;

/// 除绘制命令外，决定图形长什么样的全部条件。
#[derive(Clone, Copy, PartialEq)]
struct Place {
    scale: f32,
    origin: Vec2,
    pixels_per_point: f32,
    clip: Rect,
    layer: LayerId,
}

/// 记住上一帧的绘制命令和画出来的图形：命令没变就直接沿用，不再逐条换算、排文字。
///
/// 沿用时文字排版结果仍是同一份，后端据此能认出整帧没变，连三角网格也不用重做。
/// 一个缓存固定配一份图标来源；换图标要换新的缓存。
#[derive(Default)]
pub struct PaintCache {
    cmds: Vec<DrawCmd>,
    place: Option<Place>,
    shapes: Vec<Shape>,
    /// 用来发现字体图集重建的探针文字，见 [`PaintCache::paint`]。
    probe: Option<Arc<Galley>>,
}

impl PaintCache {
    /// 画出 `list`，效果与 [`paint`](fn@crate::paint) 相同。`list` 的内容会被取走。
    pub fn paint(
        &mut self,
        painter: &Painter,
        list: &mut DrawList,
        scale: f32,
        origin: Vec2,
        icons: &dyn IconSource,
    ) {
        let ctx = painter.ctx();
        // egui 在图集快满时会整张重建，旧排版里的字形坐标随之作废。重建会清空它的排版缓存，
        // 所以每帧要同一小段文字：拿到的还是同一份，就说明没有重建过。
        let probe = painter.layout_no_wrap("·".into(), FontId::proportional(10.), Color32::WHITE);
        let place = Place {
            scale,
            origin,
            pixels_per_point: ctx.pixels_per_point(),
            clip: painter.clip_rect(),
            layer: painter.layer_id(),
        };
        let fresh = self.place == Some(place)
            && self.probe.as_ref().is_some_and(|p| Arc::ptr_eq(p, &probe))
            && self.cmds == list.cmds;
        if fresh {
            painter.extend(self.shapes.iter().cloned());
            return;
        }
        let drawn = |g: &egui::layers::GraphicLayers| {
            g.get(place.layer).map_or(0, |l| l.all_entries().len())
        };
        let before = ctx.graphics(drawn);
        paint(painter, list, scale, origin, icons);
        self.shapes.clear();
        ctx.graphics(|g| {
            let entries = g.get(place.layer).into_iter().flat_map(|l| l.all_entries());
            self.shapes
                .extend(entries.skip(before).map(|c| c.shape.clone()));
        });
        std::mem::swap(&mut self.cmds, &mut list.cmds);
        (self.place, self.probe) = (Some(place), Some(probe));
    }
}
