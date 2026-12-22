//! 后期作物规则：咖啡、茶、啤酒花等 20 种作物的标识、光照要求与作物表装载。
//!
//! 气候窗口、阶段、基础千分件由分片给出，生长与收获沿用既有 `Plot`；
//! 本模块只补“光照夜”的判定。全部为整数与布尔运算，只依赖游戏时间，同样输入得到同样结果。

use crate::bio_crop_crossing::{crop_table_from_entries, seed_crop};
use crate::CropTable;
use serde_json::Value;

/// 本组 20 种作物的键，`base:crop_<键>`、`base:seed_<键>`、`base:produce_<键>` 三件套。
pub const CROP_KEYS: [&str; 20] = [
    "coffee", "tea", "hops", "grape", "cane", "flax", "bamboo", "cactus", "glowcap", "cocoa",
    "peanut", "cucumber", "garlic", "leek", "beet", "barley", "cotton", "sunseed", "herb",
    "shroom",
];

/// 作物的光照要求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    /// 不限光照。
    Any,
    /// 要求“夜”：头顶无天光或处于夜间；温室槽内视为满足。
    Night,
}

/// 地块的光照条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightSite {
    /// 头顶是否有天光（无遮挡）。
    pub sky_open: bool,
    /// 当前是否为夜间。
    pub night: bool,
    /// 是否位于温室槽内。
    pub greenhouse_slot: bool,
}

/// 光照要求是否满足：不限光照恒满足；“夜”在温室槽内、头顶无天光或夜间满足。
pub fn light_met(req: Light, site: LightSite) -> bool {
    match req {
        Light::Any => true,
        Light::Night => site.greenhouse_slot || !site.sky_open || site.night,
    }
}

/// 读取条目 `fields.light`：`"night"` 为夜，缺省或其他值为不限光照。
pub fn crop_light(entry: &Value) -> Light {
    match entry["fields"]["light"].as_str() {
        Some("night") => Light::Night,
        _ => Light::Any,
    }
}

/// 作物的登记标识。
pub fn crop_id(key: &str) -> String {
    format!("base:crop_{key}")
}

/// 种子的登记标识。
pub fn seed_id(key: &str) -> String {
    format!("base:seed_{key}")
}

/// 收获物的登记标识。
pub fn produce_id(key: &str) -> String {
    // 浆果作物结的就是野生浆果，同一个物品。
    if key == "berry" {
        return "base:berry".to_owned();
    }
    format!("base:produce_{key}")
}

/// 种子对应的作物键，只接受本组 20 种；其余返回空。
pub fn crop_key_of_seed(seed: &str) -> Option<&'static str> {
    let key = seed_crop(seed)?.strip_prefix("base:crop_")?.to_owned();
    CROP_KEYS.iter().copied().find(|k| *k == key)
}

/// 从分片条目装载本组作物表：只取本组 20 种，缺任何一种报错，顺序同 `CROP_KEYS`。
pub fn late_crop_table(entries: &[Value]) -> Result<CropTable, String> {
    let mut picked = Vec::new();
    for key in CROP_KEYS {
        let id = crop_id(key);
        let e = entries
            .iter()
            .find(|e| e["id"] == id.as_str())
            .ok_or_else(|| format!("missing crop entry {id}"))?;
        picked.push(e.clone());
    }
    crop_table_from_entries(&picked)
}

/// 条目要求的光照，按作物键从分片条目里查；找不到条目按不限光照。
pub fn light_of(entries: &[Value], key: &str) -> Light {
    let id = crop_id(key);
    entries
        .iter()
        .find(|e| e["id"] == id.as_str())
        .map_or(Light::Any, crop_light)
}
