//! 像素风的边框和格子：快捷栏、配方窗口共用。尺寸按“美术像素”排，
//! 一个美术像素是 [`ART`] 个界面单位，界面缩放取整数时都落在整像素上。
//! 只画几何图形，配色由调用方给出。

use crate::draw::{Color, DrawList, Rect};

/// 一个美术像素的边长，界面单位。
pub const ART: f32 = 2.0;

/// 一套立体边框配色。
#[derive(Clone, Copy, Debug)]
pub struct Bevel {
    pub fill: Color,
    /// 最外圈描边。
    pub outline: Color,
    /// 受光面（上、左）。
    pub light: Color,
    /// 背光面（下、右）。
    pub shade: Color,
}

/// 浅灰窗口与按钮。
pub const RAISED: Bevel = Bevel {
    fill: Color::rgb(0xc3c6cc),
    outline: Color::rgb(0x0b0e11),
    light: Color::rgb(0xf4f5f7),
    shade: Color::rgb(0x565a63),
};
/// 浅灰窗口里凹下去的物品格。
pub const SUNKEN: Bevel = Bevel {
    fill: Color::rgb(0x8d9098),
    outline: Color::rgb(0x8d9098),
    light: Color::rgb(0x383b42),
    shade: Color::rgb(0xf4f5f7),
};

/// 贴着 `r` 内侧画一圈斜面：上、左一色，下、右另一色。
pub fn bevel(out: &mut DrawList, r: Rect, top_left: Color, bottom_right: Color) {
    if out.look.flat() {
        return;
    }
    out.fill(Rect::new(r.x, r.y, r.w, ART), top_left);
    out.fill(Rect::new(r.x, r.y + ART, ART, r.h - ART), top_left);
    out.fill(
        Rect::new(r.x + ART, r.bottom() - ART, r.w - ART, ART),
        bottom_right,
    );
    out.fill(
        Rect::new(r.right() - ART, r.y + ART, ART, r.h - 2.0 * ART),
        bottom_right,
    );
}

/// 浮起的面板：底色、斜面、外描边。
pub fn raised(out: &mut DrawList, r: Rect, style: Bevel) {
    out.fill(r, style.fill);
    if flat_edge(out, r) {
        return;
    }
    out.frame(r, style.outline, ART);
    bevel(out, r.inset(ART), style.light, style.shade);
}

/// 凹下去的格子。
pub fn sunken(out: &mut DrawList, r: Rect, style: Bevel) {
    out.fill(r, style.fill);
    if !flat_edge(out, r) {
        bevel(out, r, style.light, style.shade);
    }
}

/// 按下的立体按钮：与 [`raised`] 相反，受光面与背光面互换。
pub fn pressed(out: &mut DrawList, r: Rect, style: Bevel) {
    out.fill(r, style.fill);
    if flat_edge(out, r) {
        return;
    }
    out.frame(r, style.outline, ART);
    bevel(out, r.inset(ART), style.shade, style.light);
}

/// 扁平外观下只描一条细边；返回是否画过。
fn flat_edge(out: &mut DrawList, r: Rect) -> bool {
    let Some(p) = out.look.palette().filter(|_| out.look.flat()) else {
        return false;
    };
    out.frame(r, p.border, 1.0);
    true
}

/// 朝左或朝右的三角箭头，画在 `r` 中间。
pub fn arrow(out: &mut DrawList, r: Rect, right: bool, color: Color) {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    for i in 0..4 {
        let half = (3 - i) as f32 * ART + ART / 2.0;
        let dx = (i as f32 - 2.0) * ART;
        let x = if right { cx + dx } else { cx - dx - ART };
        out.fill(Rect::new(x, cy - half, ART, 2.0 * half), color);
    }
}
