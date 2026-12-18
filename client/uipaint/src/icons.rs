use egui::{Color32, CornerRadius, Painter, Rect, Stroke, StrokeKind};
use mw_items::ItemId;

/// 物品图标来源。材质包合入后另写一个实现即可替换，界面代码不变。
pub trait IconSource {
    /// 在 `rect` 内画出物品。`color` 是物品数据里的主色，贴图缺失时可用它兜底。
    fn paint(&self, painter: &Painter, rect: Rect, item: ItemId, color: Color32);
}

/// 不依赖贴图的平面图标：主色底、亮暗两侧棱边，再按物品编号换一种内部花纹，
/// 让相近颜色的物品也能分辨。
#[derive(Default)]
pub struct FlatIcons;

fn shade(c: Color32, f: f32) -> Color32 {
    let tone = |v: u8| (v as f32 * f).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(tone(c.r()), tone(c.g()), tone(c.b()))
}

impl IconSource for FlatIcons {
    fn paint(&self, p: &Painter, rect: Rect, item: ItemId, color: Color32) {
        let r = rect.shrink(1.0);
        let round = CornerRadius::same(2);
        p.rect_filled(r, round, color);
        let w = r.width().max(4.0) / 6.0;
        let light = shade(color, 1.3);
        let dark = shade(color, 0.6);
        p.rect_filled(
            Rect::from_min_size(r.min, egui::vec2(r.width(), w)),
            round,
            light,
        );
        p.rect_filled(
            Rect::from_min_size(egui::pos2(r.min.x, r.max.y - w), egui::vec2(r.width(), w)),
            round,
            dark,
        );
        let inner = r.shrink(r.width() / 4.0);
        match item.0 % 4 {
            0 => {
                p.rect_stroke(inner, round, Stroke::new(1.0_f32, dark), StrokeKind::Inside);
            }
            1 => {
                p.line_segment(
                    [inner.left_bottom(), inner.right_top()],
                    Stroke::new(w * 0.7, dark),
                );
            }
            2 => {
                p.circle_filled(inner.center(), inner.width() / 3.0, dark);
            }
            _ => {
                p.rect_filled(inner.shrink(inner.width() / 5.0), round, light);
            }
        }
    }
}
