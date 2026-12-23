//! 整件放下的大型设备：每个主题一张“编号、名字、配料”的表，登记成方块、物品和配方。
//!
//! 加一个主题：写一个 `主题_items.rs`，导出 `TOPIC`，在 [`TOPICS`] 按名字加一行。
//! 方块、物品、配方、玩法包、资源包外观和数量测试都从这张总表读，不用另外登记。

use crate::shard_items::{assembled_cost, PROVISIONAL_PREFIX, STEP_MS};
use mw_items::{Catalog, DataError};
use mw_machine::machine_bodies::register_machine;
use mw_world::{BlockId, BlockRegistry, Registry, TextureLayout};
use serde_json::json;

/// 全部主题，按模块名排序，一行一个；先后就是登记顺序。
const TOPICS: &[Topic] = &[
    crate::cement_items::TOPIC,
    crate::copperworks_items::TOPIC,
    crate::photovoltaic_items::TOPIC,
    crate::press_line_items::TOPIC,
    crate::rig_stage_items::TOPIC,
    crate::steelworks_items::TOPIC,
    crate::waterworks_items::TOPIC,
];

/// 一个主题登记的东西。
pub(crate) struct Topic {
    /// 设备：有方块、物品和装配配方。
    pub machines: &'static [Entry],
    /// 厂内流转的中间料和成品：只有物品，由厂房工序产出。
    pub goods: &'static [Good],
}

/// 中间料或成品：编号、中文名、颜色。
pub(crate) type Good = (&'static str, &'static str, u32);

/// 装配工位。
const STATION: &str = "assembler";

/// 一台大型设备：方块名（不带 `base:`）、中文名、配料。
pub(crate) type Entry = (&'static str, &'static str, &'static [(&'static str, u32)]);

fn machines() -> impl Iterator<Item = &'static Entry> {
    TOPICS.iter().flat_map(|t| t.machines)
}

/// 全部设备的方块名，不带 `base:`，按登记顺序。
pub fn machine_keys() -> impl Iterator<Item = &'static str> {
    machines().map(|m| m.0)
}

/// 全部中间料和成品的键。它们没有合成配方。
pub fn goods_keys() -> impl Iterator<Item = &'static str> {
    TOPICS.iter().flat_map(|t| t.goods).map(|g| g.0)
}

/// 登记全部设备的方块，已有的跳过，返回新编号（朝北的那个）。
pub fn register_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for key in machine_keys() {
        let id = format!("base:{key}");
        if reg.lookup(&id).is_none() {
            let mut def = slots.solid(&id, TextureLayout::Cube)?;
            def.usable = true;
            ids.push(register_machine(reg, def)?);
        }
    }
    Ok(ids)
}

/// 只追加中间料和成品。核对工序用的物品表（[`crate::default_items_with`]）要它。
pub(crate) fn append_goods(catalog: &mut Catalog) -> Result<(), DataError> {
    let goods = TOPICS.iter().flat_map(|t| t.goods);
    let items = goods.map(|(key, name, color)| {
        json!({"key": key, "name": name, "category": "material", "max_stack": 64, "color": color})
    });
    catalog.append(
        &json!({ "items": items.collect::<Vec<_>>() }).to_string(),
        &json!({ "recipes": [] }).to_string(),
    )
}

/// 追加全部中间料、成品，以及设备的物品和装配配方；配料须已在表里。
/// 工时按信息时代（五档）机器的装配成本。
pub fn append_items(catalog: &mut Catalog) -> Result<(), DataError> {
    append_goods(catalog)?;
    let items = machines().map(|(key, name, _)| {
        json!({"key": key, "name": name, "category": "device", "max_stack": 64,
               "color": 14_212_328})
    });
    let time_ms = assembled_cost(5).time_ms;
    let recipes = machines().map(|(key, _, inputs)| {
        json!({
            "id": format!("{PROVISIONAL_PREFIX}line_{key}"),
            "station": STATION,
            "output": {"item": key, "count": 1},
            "inputs": inputs.iter().map(|(k, n)| json!({"item": k, "count": n})).collect::<Vec<_>>(),
            "time_ms": time_ms,
            "energy": time_ms / STEP_MS,
        })
    });
    let (items, recipes): (Vec<_>, Vec<_>) = (items.collect(), recipes.collect());
    catalog.append(
        &json!({ "items": items }).to_string(),
        &json!({ "recipes": recipes }).to_string(),
    )
}

/// 三样通用配料：钛板、钛齿轮、五档控制板。
pub(crate) const fn parts(plates: u32, gears: u32, boards: u32) -> [(&'static str, u32); 3] {
    [
        ("plate_titanium", plates),
        ("gear_titanium", gears),
        ("control_board_t5", boards),
    ]
}
