//! 按饮食内容表的五个模板展开首批菜品。饱足、类别与多样性键均由规则库合成。
use mw_diet::{compose, Category, Dish, DishTemplate, Fill, Ingredient, Need, Slot};
use std::collections::BTreeMap;

pub(super) type Menu = BTreeMap<String, (Dish, Need)>;

fn ingredient(key: &str) -> Ingredient {
    use Category::*;
    let (id, kind, satiety) = match key {
        "meat" => ("base:raw_meat".into(), MeatEgg, 3),
        "egg" => ("base:egg".into(), MeatEgg, 2),
        "milk" => ("base:milk".into(), Dairy, 2),
        "wheat" | "rye" | "rice" | "maize" => (format!("base:flour_{key}"), Grain, 2),
        "bean" | "potato" | "pumpkin" => (format!("base:produce_{key}"), Produce, 2),
        "berry" => ("base:berry".to_owned(), Produce, 1),
        _ => (format!("base:produce_{key}"), Produce, 1),
    };
    Ingredient {
        id,
        label: key.into(),
        category: Some(kind),
        satiety,
        fillable: true,
    }
}

fn register(menu: &mut Menu, kind: &str, processes: &[&str], parts: &[(&str, u8)]) {
    let suffix = parts.iter().map(|p| p.0).collect::<Vec<_>>().join("_");
    let id = format!("base:dish_{kind}_{suffix}");
    let ingredients = parts.iter().map(|p| ingredient(p.0)).collect::<Vec<_>>();
    let mut picks = vec![];
    let mut slots = vec![];
    let mut items = vec![];
    for ((_, n), ing) in parts.iter().zip(&ingredients) {
        picks.push(vec![ing; *n as usize]);
        slots.push(Slot {
            fill: Fill::Cat(ing.category.expect("内置食材都有分类")),
            min: *n,
            max: *n,
        });
        items.push((ing.id.clone(), u32::from(*n)));
    }
    let template = DishTemplate {
        key: kind.into(),
        name: id.clone(),
        slots,
        name_empty: None,
        processes: processes.iter().map(|s| (*s).into()).collect(),
    };
    let dish = compose(&template, &picks).expect("内置食材符合模板");
    let need = Need {
        items,
        processes: template.processes,
        water_micro: 0,
    };
    menu.insert(id, (dish, need));
}

pub(super) fn menu() -> &'static Menu {
    static MENU: std::sync::OnceLock<Menu> = std::sync::OnceLock::new();
    MENU.get_or_init(build)
}
fn build() -> Menu {
    let mut m = Menu::new();
    for protein in ["meat", "egg"] {
        register(&mut m, "fry", &["煎"], &[(protein, 1)]);
        for v in ["tomato", "chili", "bean", "potato"] {
            register(&mut m, "fry", &["煎"], &[(v, 1), (protein, 1)]);
        }
        for v in [
            "berry", "carrot", "cabbage", "potato", "bean", "pumpkin", "tomato", "chili", "melon",
        ] {
            register(&mut m, "stew", &["切", "煮"], &[(v, 2), (protein, 1)]);
        }
    }
    for flour in ["wheat", "rye", "rice", "maize"] {
        register(&mut m, "bake", &["烤"], &[(flour, 2)]);
        for topping in ["berry", "pumpkin", "carrot", "milk", "egg"] {
            register(&mut m, "bake", &["烤"], &[(flour, 2), (topping, 1)]);
        }
    }
    for fruit in ["berry", "melon", "tomato", "carrot", "pumpkin"] {
        register(&mut m, "drink", &["榨"], &[(fruit, 2)]);
        register(&mut m, "drink", &["榨"], &[(fruit, 2), ("milk", 1)]);
    }
    for v in [
        "berry", "tomato", "chili", "carrot", "cabbage", "pumpkin", "melon", "bean",
    ] {
        register(&mut m, "paste", &["切", "发酵"], &[(v, 2)]);
    }
    crate::menu_later::add_later(&mut m);
    m
}
