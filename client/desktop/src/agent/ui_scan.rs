//! 从 `mw-ui` 的 `DrawList` 提取可见可交互元素（按钮、物品槽等）的标签与逻辑矩形。
//!
//! 说明：基于绘制命令启发式提取，能够覆盖标题菜单、暂停菜单、设置页、背包和机器界面里的
//! 标准按钮与物品格；直接由 `egui` 画出的叠加面板（聊天框、地图、部分自定义弹窗）不在此列表内。

use mw_ui::draw::{DrawCmd, DrawList, Rect};
use serde_json::{json, Value};

/// 提取到的界面元素。
#[derive(Clone, Debug, PartialEq)]
pub struct UiElement {
    /// 元素标识（同一帧内唯一）。
    pub id: String,
    /// 可见文字标签（物品槽可能为空或为物品编号）。
    pub label: String,
    /// 窗口逻辑像素矩形 `[x, y, w, h]`，与 `agent.mouse` 同一坐标系。
    pub rect: [f32; 4],
    /// 是否可交互（根据文字色亮度近似判断禁用按钮）。
    pub enabled: bool,
}

impl UiElement {
    /// 转为约定 JSON 对象。
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "label": self.label,
            "rect": self.rect,
            "enabled": self.enabled,
        })
    }
}

fn is_box_candidate(r: Rect) -> bool {
    r.w >= 18.0 && r.h >= 16.0 && r.w <= 640.0 && r.h <= 120.0
}

fn find_box(boxes: &[Rect], x: f32, y: f32) -> Option<Rect> {
    boxes
        .iter()
        .rev()
        .copied()
        .find(|r| r.contains(x, y + 4.0) || r.contains(x, y))
}

/// 扫描绘制列表并按 `scale` 换算为窗口逻辑像素矩形。
pub fn scan(list: &DrawList, scale: f32) -> Vec<UiElement> {
    let s = if scale > 0.0 && scale.is_finite() {
        scale
    } else {
        1.0
    };
    let mut boxes: Vec<Rect> = Vec::new();
    let mut out: Vec<UiElement> = Vec::new();
    let mut seen_rects: Vec<[i32; 4]> = Vec::new();

    for cmd in &list.cmds {
        match cmd {
            DrawCmd::Fill { rect, .. } | DrawCmd::Frame { rect, .. } => {
                if is_box_candidate(*rect) {
                    boxes.push(*rect);
                }
            }
            DrawCmd::Text {
                x, y, text, color, ..
            } => {
                let label = text.trim();
                if label.is_empty() {
                    continue;
                }
                let Some(r) = find_box(&boxes, *x, *y) else {
                    continue;
                };
                // 避免把小角标（如槽位数量）当成按钮。
                if r.w < 42.0 && label.chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                let key = [
                    (r.x * 10.0) as i32,
                    (r.y * 10.0) as i32,
                    (r.w * 10.0) as i32,
                    (r.h * 10.0) as i32,
                ];
                if seen_rects.contains(&key) {
                    continue;
                }
                seen_rects.push(key);
                let enabled = is_enabled_color(*color);
                out.push(UiElement {
                    id: format!("btn_{}", out.len()),
                    label: label.to_string(),
                    rect: [r.x * s, r.y * s, r.w * s, r.h * s],
                    enabled,
                });
            }
            DrawCmd::Item { rect, item, .. } => {
                let r = *rect;
                let key = [
                    (r.x * 10.0) as i32,
                    (r.y * 10.0) as i32,
                    (r.w * 10.0) as i32,
                    (r.h * 10.0) as i32,
                ];
                if seen_rects.contains(&key) {
                    continue;
                }
                seen_rects.push(key);
                out.push(UiElement {
                    id: format!("slot_{}", out.len()),
                    label: format!("item#{}", item.0),
                    rect: [r.x * s, r.y * s, r.w * s, r.h * s],
                    enabled: true,
                });
            }
        }
    }
    out
}

fn is_enabled_color(c: mw_ui::draw::Color) -> bool {
    use mw_ui::draw::Color;
    // 对照 Classic / Light / Dark / Raw 四套皮肤的次要（禁用）文字色判定。
    c.3 >= 160
        && !matches!(
            c,
            Color(0x44, 0x47, 0x4f, _)
                | Color(0x50, 0x54, 0x5c, _)
                | Color(0xa9, 0xb4, 0xbd, _)
                | Color(0x8d, 0x9a, 0xa2, _)
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_ui::draw::{Align, Color};

    #[test]
    fn extracts_button_rect_in_logical_pixels() {
        let mut list = DrawList::default();
        list.fill(Rect::new(100.0, 200.0, 200.0, 34.0), Color::rgb(0x404040));
        list.frame(
            Rect::new(100.0, 200.0, 200.0, 34.0),
            Color::rgb(0x808080),
            1.0,
        );
        list.text(
            200.0,
            210.0,
            "新建世界",
            14.0,
            Color::rgb(0x2b2e35),
            Align::Center,
        );
        list.fill(Rect::new(100.0, 250.0, 200.0, 34.0), Color::rgb(0xc6c6c6));
        list.text(
            200.0,
            260.0,
            "继续游戏",
            14.0,
            Color::rgb(0x44474f),
            Align::Center,
        );
        let elems = scan(&list, 2.0);
        assert_eq!(elems.len(), 2);
        assert_eq!(elems[0].label, "新建世界");
        assert_eq!(elems[0].rect, [200.0, 400.0, 400.0, 68.0]);
        assert!(elems[0].enabled);
        assert_eq!(elems[1].label, "继续游戏");
        assert!(!elems[1].enabled);
    }
}
