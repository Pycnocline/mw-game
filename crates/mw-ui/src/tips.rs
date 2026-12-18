//! 物品悬停提示的内容：平时只有名字，打开“物品高级提示”后再加 id、类别和堆叠上限。
//!
//! 开关是整个界面共用的一个全局设置，由外壳每帧按设置写入 [`set_advanced`]，
//! 各个界面不必逐层传参。

use mw_items::{Category, ItemId, ItemRegistry};
use std::sync::atomic::{AtomicBool, Ordering};

static ADVANCED: AtomicBool = AtomicBool::new(false);

/// 打开或关闭物品高级提示。
pub fn set_advanced(on: bool) {
    ADVANCED.store(on, Ordering::Relaxed);
}

/// 高级提示现在是否开着。
pub fn advanced() -> bool {
    ADVANCED.load(Ordering::Relaxed)
}

fn category_text(c: Category) -> &'static str {
    match c {
        Category::Tool => "工具",
        Category::Device => "设备",
        Category::Block => "方块",
        Category::Material => "材料",
        Category::Other => "其他",
    }
}

/// 一个物品的提示行：第一行名字；高级提示开着时再有 id、类别、堆叠上限。
pub fn item_lines(reg: &ItemRegistry, item: ItemId) -> Vec<String> {
    let def = reg.get(item);
    let mut lines = vec![def.name.clone()];
    if advanced() {
        lines.push(format!("base:{}", def.key));
        lines.push(format!("类别：{}", category_text(def.category)));
        lines.push(format!("堆叠上限：{}", def.max_stack));
    }
    lines
}
