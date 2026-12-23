//! 物品悬停提示的内容：平时是名字和指令里用的标准名，打开“物品高级提示”后再加类别和堆叠上限。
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

fn food_group_text(group: &str) -> String {
    let key = match group {
        "grain" => "ui.tips.food_group.grain",
        "produce" => "ui.tips.food_group.produce",
        "meat_egg" => "ui.tips.food_group.meat_egg",
        "dairy" => "ui.tips.food_group.dairy",
        "plant_protein" => "ui.tips.food_group.plant_protein",
        _ => return group.to_owned(),
    };
    crate::i18n::tr(key)
}

fn format_permille_pct(permille: u16) -> String {
    if permille % 10 == 0 {
        format!("{}", permille / 10)
    } else {
        format!("{}.{}", permille / 10, permille % 10)
    }
}

/// 一个物品的提示行：名字、标准名；护甲/食物再附属性；高级提示开着时再有类别、堆叠上限。
pub fn item_lines(reg: &ItemRegistry, item: ItemId) -> Vec<String> {
    let def = reg.get(item);
    let mut lines = vec![
        crate::i18n::item_def_name(def),
        mw_core::names::standard_name(&def.key),
    ];
    if let Some(armor) = &def.armor {
        lines.push(crate::i18n::tr_args(
            "ui.tips.armor_defense",
            &[("defense", &armor.defense.to_string())],
        ));
        if armor.toughness > 0 {
            lines.push(crate::i18n::tr_args(
                "ui.tips.armor_toughness",
                &[("toughness", &armor.toughness.to_string())],
            ));
        }
        if armor.knockback_resistance_permille > 0 {
            let pct = format_permille_pct(armor.knockback_resistance_permille);
            lines.push(crate::i18n::tr_args(
                "ui.tips.armor_knockback",
                &[("pct", &pct)],
            ));
        }
    }
    if let Some(food) = &def.food {
        let sat = format!("{:.1}", food.effective_saturation_milli() as f32 / 1000.0);
        lines.push(crate::i18n::tr_args(
            "ui.tips.food_stats",
            &[("satiety", &food.satiety.to_string()), ("sat", &sat)],
        ));
        if !food.groups.is_empty() {
            let joined = food
                .groups
                .iter()
                .map(|g| food_group_text(g))
                .collect::<Vec<_>>()
                .join(" / ");
            lines.push(crate::i18n::tr_args(
                "ui.tips.food_groups",
                &[("groups", &joined)],
            ));
        }
    }
    if advanced() {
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

/// 一堆物品的提示行：在 [`item_lines`] 基础上，为工具和护甲追加当前与最大耐久。
pub fn stack_lines(reg: &ItemRegistry, stack: ItemStack) -> Vec<String> {
    let mut lines = item_lines(reg, stack.item);
    if let Some((cur, max)) = reg
        .tool_durability(stack)
        .or_else(|| reg.armor_durability(stack))
    {
        lines.push(crate::i18n::tr_args(
            "ui.tips.durability",
            &[("cur", &cur.to_string()), ("max", &max.to_string())],
        ));
    }
    lines
}
