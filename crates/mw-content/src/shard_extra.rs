//! 魔法与终局分片的接入：`item` 条目追加为物品，`block` 条目登记为占位整格方块并追加同名放置物品。
//!
//! 两张分组表见 [`MAGIC_GROUPS`](crate::shard_items::MAGIC_GROUPS) 与
//! [`ENDGAME_GROUPS`](crate::shard_items::ENDGAME_GROUPS)；`fluid`、`data`、`material` 条目不接。
//! 方块全部是只能放置的占位整格方块（机器行为待规则模块接线），外观按键名取资源包里的同名贴图。
//! 追加顺序为分组顺序、组内条目顺序：先全部 `item` 条目，再全部 `block` 条目的放置物品，已有编号不变。
//! 物品表里已有的同名物品、同名方块跳过，并计入报告。

use std::collections::BTreeSet;

use mw_items::{Catalog, DataError, ItemRegistry};
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry, TextureLayout};
use serde_json::{json, Value};

use crate::shard::load_shard;
use crate::shard_items::{item_key, ShardGroup, DEFAULT_COLOR, DEFAULT_STACK};
use crate::shard_names::zh_name;

/// 已由玩法模块声明句柄的方块标识（`mw-mod-magic` 的 `MagicModule` 登记），分片里的同名条目跳过，
/// 既不登记方块也不追加放置物品，不重复登记。
pub const DECLARED_BY_MODULE: &[&str] = &[
    "essence_pot",
    "infusion_pedestal_center",
    "infusion_pedestal_side",
];

fn declared(id: &str) -> bool {
    DECLARED_BY_MODULE.contains(&item_key(id))
}

/// 一次接入的结果统计。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtraReport {
    /// 由 `item` 条目追加的物品数。
    pub items_added: usize,
    /// 由 `block` 条目追加的放置物品数。
    pub placement_items_added: usize,
    /// 与已有物品同名而跳过的条目数。
    pub skipped: usize,
}

/// 一个待登记的占位方块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtraBlock {
    /// 分片标识，如 `base:star_forge_core`。
    pub id: String,
    /// 去掉前缀的键，同时是放置物品键。
    pub key: String,
}

fn entries(groups: &[ShardGroup], kind: &str) -> Result<Vec<(String, String)>, DataError> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for g in groups {
        let shard = load_shard(g.json).map_err(|e| DataError(format!("{}: {e}", g.name)))?;
        for e in shard.entries.iter().filter(|e| e.kind == kind) {
            if seen.insert(e.id.clone()) {
                let name = e.fields.get("name").and_then(Value::as_str);
                out.push((e.id.clone(), name.unwrap_or_default().to_owned()));
            }
        }
    }
    Ok(out)
}

/// 分组里全部 `block` 条目，按登记顺序，重复标识只留第一个。
pub fn extra_blocks(groups: &[ShardGroup]) -> Result<Vec<ExtraBlock>, DataError> {
    Ok(entries(groups, "block")?
        .into_iter()
        .filter(|(id, _)| !declared(id))
        .map(|(id, _)| ExtraBlock {
            key: item_key(&id).to_owned(),
            id,
        })
        .collect())
}

/// 带着批量钻机方块的分组。
const DRILL_GROUP: &str = "endgame-cls-dense-core";

/// 把占位方块追加到方块表末尾，返回新登记的编号。表里已有的同名方块跳过。
pub fn register_extra_blocks(
    reg: &mut Registry,
    groups: &[ShardGroup],
) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for b in extra_blocks(groups).map_err(|e| e.0)? {
        if reg.lookup(&b.id).is_some() {
            continue;
        }
        let mut def: BlockDef = slots.solid(&b.id, TextureLayout::Cube)?;
        if let Some((level, color)) = glow(&b.id) {
            def.emission = level;
            def.emission_color = color;
        }
        ids.push(mw_machine::machine_bodies::register_machine(reg, def)?);
    }
    // 批量钻机不在分片里，跟着终局分组接在占位方块之后。
    if groups.iter().any(|g| g.name == DRILL_GROUP) {
        use crate::endgame_recipes::{BULK_FURNACE_KEYS, DRILL_KEYS};
        for key in DRILL_KEYS.into_iter().chain(BULK_FURNACE_KEYS) {
            let id = format!("base:{key}");
            if reg.lookup(&id).is_none() {
                let def = slots.solid(&id, TextureLayout::Cube)?;
                ids.push(mw_machine::machine_bodies::register_machine(reg, def)?);
            }
        }
        ids.extend(crate::whole_machines::register_blocks(reg)?);
    }
    Ok(ids)
}

/// 装饰灯的亮度与光色。
fn glow(id: &str) -> Option<(u8, [u8; 3])> {
    Some(match id.strip_prefix("base:deco_")? {
        "star_lamp" => (14, [255, 190, 90]),
        "lamp" | "chandelier" => (14, [255, 192, 112]),
        "float_candle" => (11, [255, 190, 110]),
        "glow_stone" => (12, [255, 214, 150]),
        "resolver_ring_lamp" => (14, [90, 220, 255]),
        "crystal_lamp" => (14, [190, 120, 255]),
        "catalyst_glow_conduit" => (14, [120, 255, 140]),
        "star_forge_sun_model" => (15, [255, 240, 200]),
        _ => return None,
    })
}

/// 带着工装与矿晶的分组。
const TEXTILE_GROUP: &str = "magic-fiber-weaving-equipment";

/// 追加 `groups` 的物品与方块放置物品。`known` 是追加前已登记的物品表，同名的跳过。
///
/// 占位内容暂无合成途径，配方随规则模块接线时补；目前只有矿晶带粉碎配方。
pub fn append_extra_items(
    catalog: &mut Catalog,
    known: &ItemRegistry,
    groups: &[ShardGroup],
) -> Result<ExtraReport, DataError> {
    let mut report = ExtraReport::default();
    let mut taken = BTreeSet::new();
    let mut rows: Vec<Value> = Vec::new();
    for (kind, category) in [("item", "material"), ("block", "device")] {
        for (id, fallback) in entries(groups, kind)? {
            let key = item_key(&id);
            if declared(&id) || known.id(key).is_some() || !taken.insert(key.to_owned()) {
                report.skipped += 1;
                continue;
            }
            let name = zh_name(key)
                .or(Some(fallback.as_str()).filter(|n| !n.is_empty()))
                .unwrap_or(key);
            let mut row = json!({"key": key, "name": name, "category": category,
                                 "max_stack": DEFAULT_STACK, "color": DEFAULT_COLOR});
            crate::shard_extra_textile::dress(key, &mut row);
            rows.push(row);
            if kind == "item" {
                report.items_added += 1;
            } else {
                report.placement_items_added += 1;
            }
        }
    }
    let recipes = if groups.iter().any(|g| g.name == TEXTILE_GROUP) {
        crate::shard_extra_textile::crush_recipes(catalog)
    } else {
        Vec::new()
    };
    catalog.append(
        &json!({ "items": rows }).to_string(),
        &json!({ "recipes": recipes }).to_string(),
    )?;
    Ok(report)
}
