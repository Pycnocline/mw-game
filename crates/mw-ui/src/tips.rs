//! 物品悬停提示的内容：平时只有名字，打开“物品高级提示”后再加 id、类别和堆叠上限。
//!
//! 开关是整个界面共用的一个全局设置，由外壳每帧按设置写入 [`set_advanced`]，
//! 各个界面不必逐层传参。

use mw_items::{Category, ItemId, ItemRegistry, ItemStack};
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

fn category_text(c: Category) -> String {
    let key = match c {
        Category::Tool => "ui.tips.cat.tool",
        Category::Device => "ui.tips.cat.device",
        Category::Block => "ui.tips.cat.block",
        Category::Material => "ui.tips.cat.material",
        Category::Other => "ui.tips.cat.other",
    };
    crate::i18n::tr(key)
}

/// 一个物品的提示行：第一行名字；高级提示开着时再有 id、类别、堆叠上限。
pub fn item_lines(reg: &ItemRegistry, item: ItemId) -> Vec<String> {
    let def = reg.get(item);
    let mut lines = vec![crate::i18n::item_def_name(def)];
    if advanced() {
        lines.push(format!("base:{}", def.key));
        let cat = category_text(def.category);
        lines.push(crate::i18n::tr_args(
            "ui.tips.category",
            &[("category", &cat)],
        ));
        lines.push(crate::i18n::tr_args(
            "ui.tips.max_stack",
            &[("count", &def.max_stack.to_string())],
        ));
    }
    lines
}

/// 配方界面里的提示行：名字下面再标一行来源。
pub(crate) fn sourced_lines(reg: &ItemRegistry, item: ItemId) -> Vec<String> {
    let mut lines = item_lines(reg, item);
    lines.push(crate::i18n::tr("ui.tips.source"));
    lines
}

/// 一堆物品的提示行：在 [`item_lines`] 基础上，为工具追加当前与最大耐久。
pub fn stack_lines(reg: &ItemRegistry, stack: ItemStack) -> Vec<String> {
    let mut lines = item_lines(reg, stack.item);
    if let Some((cur, max)) = reg.tool_durability(stack) {
        lines.push(crate::i18n::tr_args(
            "ui.tips.durability",
            &[("cur", &cur.to_string()), ("max", &max.to_string())],
        ));
    }
    lines
}
