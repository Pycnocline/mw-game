use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Grain,
    Produce,
    MeatEgg,
    Dairy,
    PlantProtein,
}
pub const NUTRIENT_CATS: [Category; 4] = [
    Category::Grain,
    Category::Produce,
    Category::MeatEgg,
    Category::Dairy,
];

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Ingredient {
    pub id: String,
    pub label: String,
    pub category: Option<Category>,
    pub satiety: u32,
    pub fillable: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fill {
    Cat(Category),
    Any,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Slot {
    pub fill: Fill,
    pub min: u8,
    pub max: u8,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DishTemplate {
    pub key: String,
    pub processes: Vec<String>,
    pub slots: Vec<Slot>,
    pub name: String,
    pub name_empty: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DishData {
    pub templates: Vec<DishTemplate>,
    pub ingredients: Vec<Ingredient>,
}
impl DishData {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let data: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut ids = BTreeSet::new();
        for i in &data.ingredients {
            if i.id.is_empty()
                || i.id.contains('+')
                || !ids.insert(&i.id)
                || (matches!(i.id.as_str(), "base:tofu" | "tofu")
                    && i.category != Some(Category::PlantProtein))
            {
                return Err(format!("invalid ingredient {}", i.id));
            }
        }
        let mut keys = BTreeSet::new();
        for t in &data.templates {
            if t.key.is_empty()
                || !keys.insert(&t.key)
                || t.slots.is_empty()
                || t.slots.iter().any(|s| s.min > s.max)
                || t.processes.len() > 255
                || t.processes
                    .iter()
                    .any(|p| matches!(p.as_str(), "磨" | "搅" | "晾"))
            {
                return Err(format!("invalid dish template {}", t.key));
            }
        }
        Ok(data)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dish {
    pub key: String,
    pub template: String,
    pub name: String,
    pub base_satiety: u32,
    pub categories: Vec<Category>,
    pub process_count: u8,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposeError {
    NotFillable(String),
    SlotCount { slot: usize, got: u8 },
    WrongCategory { slot: usize, id: String },
}

pub fn dish_satiety(sum: u32, process_count: u8) -> u32 {
    (u64::from(sum) * (100 + 15 * u64::from(process_count)) / 100).min(u64::from(u32::MAX)) as u32
}

pub fn compose(t: &DishTemplate, picks: &[Vec<&Ingredient>]) -> Result<Dish, ComposeError> {
    let mut ids = BTreeSet::new();
    let mut categories = BTreeSet::new();
    let mut labels = Vec::new();
    let mut total = 0u32;
    if picks.len() != t.slots.len() {
        let slot = picks.len().min(t.slots.len());
        return Err(ComposeError::SlotCount {
            slot,
            got: picks.get(slot).map_or(0, |p| p.len().min(255) as u8),
        });
    }
    for (slot, (def, values)) in t.slots.iter().zip(picks).enumerate() {
        if !(usize::from(def.min)..=usize::from(def.max)).contains(&values.len()) {
            return Err(ComposeError::SlotCount {
                slot,
                got: values.len().min(255) as u8,
            });
        }
        let mut seen = BTreeSet::new();
        let mut label = String::new();
        for v in values {
            if !v.fillable {
                return Err(ComposeError::NotFillable(v.id.clone()));
            }
            if matches!(def.fill,Fill::Cat(cat) if v.category!=Some(cat)) {
                return Err(ComposeError::WrongCategory {
                    slot,
                    id: v.id.clone(),
                });
            }
            total = total.saturating_add(v.satiety);
            ids.insert(v.id.as_str());
            categories.extend(v.category);
            if seen.insert(&v.label) {
                label.push_str(&v.label);
            }
        }
        labels.push(label);
    }
    let mut name = if picks.iter().any(Vec::is_empty) {
        t.name_empty.as_ref().unwrap_or(&t.name).clone()
    } else {
        t.name.clone()
    };
    for (i, label) in labels.iter().enumerate() {
        name = name.replace(&format!("{{{i}}}"), label);
    }
    let key = format!(
        "{}:{}",
        t.key,
        ids.into_iter().collect::<Vec<_>>().join("+")
    );
    let process_count = t.processes.len().min(255) as u8;
    Ok(Dish {
        key,
        template: t.key.clone(),
        name,
        base_satiety: dish_satiety(total, process_count),
        categories: categories.into_iter().collect(),
        process_count,
    })
}

pub fn missing_processes(t: &DishTemplate, have: &BTreeSet<String>) -> Vec<String> {
    t.processes
        .iter()
        .filter(|p| !have.contains(*p))
        .cloned()
        .collect()
}

pub const PROVIDES: &[(&str, &[&str])] = &[
    ("base:cookware_board", &["切"]),
    ("base:cookware_clay_pot", &["煮"]),
    ("base:cookware_pan", &["煎"]),
    ("base:cookware_earth_oven", &["烤"]),
    ("base:cookware_juicer", &["榨"]),
    ("base:cookware_ferment_jar", &["发酵"]),
    ("base:stove_electric_t1", &["煮", "煎", "烤"]),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MealClass {
    Snack,
    Light,
    Meal,
    Feast,
}
pub fn meal_class(base_satiety: u32) -> (MealClass, u32) {
    match base_satiety {
        0..=2 => (MealClass::Snack, 800),
        3..=5 => (MealClass::Light, 1200),
        6..=9 => (MealClass::Meal, 1600),
        _ => (MealClass::Feast, 2400),
    }
}
