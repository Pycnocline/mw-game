//! 整台放下的大型设备：把一张“编号、名字、配料”的表登记成方块、物品和配方。

use crate::shard_items::{assembled_cost, PROVISIONAL_PREFIX, STEP_MS};
use mw_items::{Catalog, DataError};
use mw_machine::machine_bodies::register_machine;
use mw_world::{BlockId, BlockRegistry, Registry, TextureLayout};
use serde_json::json;

/// 装配工位。
const STATION: &str = "assembler";

/// 一台大型设备：方块名（不带 `base:`）、中文名、配料。
pub(crate) type Entry = (&'static str, &'static str, &'static [(&'static str, u32)]);

/// 登记这些设备的方块，已有的跳过，返回新编号（朝北的那个）。
pub(crate) fn register(reg: &mut Registry, entries: &[Entry]) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for (key, ..) in entries {
        let id = format!("base:{key}");
        if reg.lookup(&id).is_none() {
            let mut def = slots.solid(&id, TextureLayout::Cube)?;
            def.usable = true;
            ids.push(register_machine(reg, def)?);
        }
    }
    Ok(ids)
}

/// 追加这些设备的物品和装配配方；配料须已在表里。工时按信息时代（五档）机器的装配成本。
pub(crate) fn append(catalog: &mut Catalog, entries: &[Entry]) -> Result<(), DataError> {
    let items = entries.iter().map(|(key, name, _)| {
        json!({"key": key, "name": name, "category": "device", "max_stack": 64,
               "color": 14_212_328})
    });
    let time_ms = assembled_cost(5).time_ms;
    let recipes = entries.iter().map(|(key, _, inputs)| {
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
