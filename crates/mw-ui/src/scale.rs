//! 界面缩放：设置里的值（0 为自动）加上窗口大小，得出实际用的缩放。
//!
//! 规则：自动档取窗口放得下全部界面的最大整数倍；手动值太大时降到放得下为止。
//! 所有菜单和窗口都按 [`content_min`] 这个最小内容尺寸来算，所以同一个缩放对哪个界面都不越界。

use crate::inventory_layout::{tallest_panel, widest_panel};

/// 最宽的设置页宽度，点。
pub const SETTINGS_WIDTH: f32 = 520.0;

/// 能放下全部界面所需的最小内容尺寸（宽，高），单位是缩放前的界面点。
pub fn content_min() -> (f32, f32) {
    (
        SETTINGS_WIDTH.max(widest_panel()),
        tallest_panel().max(340.0),
    )
}

/// 自动档能选的最大整数倍。
const MAX_AUTO: u32 = 4;

/// 实际缩放。`setting` 是设置里的值，0 为自动；`window` 是窗口大小（和缩放后要放的东西
/// 用同一单位，通常是 egui 点）。结果不小于 0.5。
pub fn effective_scale(setting: f32, window: (f32, f32)) -> f32 {
    let (need_w, need_h) = content_min();
    let fit = (window.0 / need_w).min(window.1 / need_h);
    if setting <= 0.0 {
        return (1..=MAX_AUTO)
            .rev()
            .map(|n| n as f32)
            .find(|n| *n <= fit)
            .unwrap_or(fit)
            .max(0.5);
    }
    setting.min(fit).max(0.5)
}
