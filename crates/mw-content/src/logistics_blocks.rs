//! 物流分片里已接线的方块：高档箱、高档与大容量储罐，以及封闭、宽口和宽封闭物品管。
//!
//! 只登记游戏里真的会运转的方块，名单与 `docs/design/logistics` 的分片条目一一对应，
//! 由 `tests/logistics_blocks.rs` 对照分片目录核对。登记顺序固定，调用方应把它放在
//! 现有全部方块之后，旧编号不变。方块与放置物品同名（去掉 `base:`）。

use mw_world::{BlockDef, BlockId, BlockRegistry, Registry, StateKind, TextureLayout};

use crate::shard::load_shard;
use crate::shard_items::{is_pack_owned, INDUSTRY_GROUPS};

/// 物流方块的外观与交互类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogisticsLook {
    /// 箱子：四面贴图，右键开窗。
    Chest,
    /// 储罐：上下盖，右键开窗。
    Tank,
    /// 物品管：细连接件，不挡视线。
    Pipe,
    /// 分叉管：与物品管同形，没有窗口。
    Fork,
    /// 分拣管：与物品管同形，右键开分拣名单窗口。
    Sorter,
    /// 管件的驱动件（手摇柄、发条盒、小型动力机）：整格方块，右键使用。
    Part,
    /// 后期分片的占位方块：整格实心，不可交互，规则模块尚未接入运转。
    Shell,
    /// 直插方块：六向整格，正面出货、背面进货。
    Inline,
}

/// 一个待登记的物流方块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogisticsBlock {
    /// 分片标识，如 `base:chest_t2`。
    pub id: String,
    /// 去掉前缀的键，同时是放置物品键。
    pub key: String,
    /// 外观类别。
    pub look: LogisticsLook,
}

fn block(key: String, look: LogisticsLook) -> LogisticsBlock {
    LogisticsBlock {
        id: format!("base:{key}"),
        key,
        look,
    }
}

/// 全部已接线的物流方块，按登记顺序排列。
pub fn logistics_blocks() -> Vec<LogisticsBlock> {
    let mut out = Vec::new();
    for t in 1..=3 {
        out.push(block(format!("chest_t{t}"), LogisticsLook::Chest));
    }
    for t in 1..=2 {
        out.push(block(format!("tank_t{t}"), LogisticsLook::Tank));
    }
    for t in 0..=7 {
        out.push(block(format!("mass_tank_t{t}"), LogisticsLook::Tank));
    }
    for stem in ["pipe_sealed", "pipe_wide", "pipe_wide_sealed"] {
        for t in 0..=7 {
            out.push(block(format!("{stem}_t{t}"), LogisticsLook::Pipe));
        }
    }
    // 过滤管、限量管、抽取管：单个方块，没有档位，连线与 0 档物品管相同。
    for key in ["pipe_filter", "pipe_limiter", "pipe_extractor"] {
        out.push(block(key.to_owned(), LogisticsLook::Pipe));
    }
    // 抽取管的驱动件（手摇柄、发条盒、小型动力机）和传输节点。
    for key in [
        "hand_crank",
        "clockwork_box",
        "small_driver",
        "transfer_node",
    ] {
        out.push(block(key.to_owned(), LogisticsLook::Part));
    }
    // 分叉管与分拣管放在最后，已有方块的编号不变。
    out.push(block("pipe_fork".into(), LogisticsLook::Fork));
    out.push(block("pipe_sorter".into(), LogisticsLook::Sorter));
    // 抽屉柜（分片 logistics-drawers）：三种柜是每格容量独立的箱子，联柜器暂为占位整格。
    for key in ["drawer_1", "drawer_2", "drawer_4", "drawer_convert"] {
        out.push(block(key.to_owned(), LogisticsLook::Chest));
    }
    out.push(block("drawer_hub".into(), LogisticsLook::Shell));
    // 调度节点：贴在容器和管之间的整格方块，由调度网运转。
    out.push(block("route_node".into(), LogisticsLook::Part));
    out.push(block("route_desk_block".into(), LogisticsLook::Part));
    for b in later_blocks() {
        if out.iter().all(|o| o.key != b.key) {
            out.push(b);
        }
    }
    // 工厂控制器与控制线缆排在最后。线缆与管子同形，但不运货。
    out.push(block("controller".into(), LogisticsLook::Part));
    out.push(block("control_cable".into(), LogisticsLook::Pipe));
    out
}

/// 后期物流与工具分组（目录名以 `logistics-`、`tools-` 开头、含 `-later`，含 `-later-N` 编号分组），
/// 以及全部生物类分组（目录名以 `bio-` 开头，含首期组）里的 `block` 条目，按分组表顺序与组内顺序。
///
/// 全部是占位外观的整格方块，只能放置，机器行为待规则模块接线。与已列名单同名的条目跳过，
/// 归属玩法包的键（见 [`is_pack_owned`]）也跳过。
pub fn later_blocks() -> Vec<LogisticsBlock> {
    let mut out: Vec<LogisticsBlock> = Vec::new();
    for g in INDUSTRY_GROUPS {
        let late = (g.name.starts_with("logistics-") || g.name.starts_with("tools-"))
            && g.name.contains("-later");
        if !(late || g.name.starts_with("bio-")) {
            continue;
        }
        let shard = load_shard(g.json).expect("内置分片应能解析");
        for e in shard.entries.iter().filter(|e| e.kind == "block") {
            let key = e.id.strip_prefix("base:").unwrap_or(&e.id);
            if is_pack_owned(key) {
                continue;
            }
            if out.iter().all(|b| b.key != key) {
                out.push(block(key.to_owned(), later_look(key)));
            }
        }
    }
    out
}

/// 后期分组里已经接上运转的方块外观；其余仍是占位整格。
fn later_look(key: &str) -> LogisticsLook {
    match key {
        "chest_vacuum" | "chest_display" | "chest_blast" | "drawer_slim_2" | "drawer_slim_4"
        | "buffer_chest_t0" | "buffer_chest_t1" | "buffer_chest_t2" | "buffer_chest_t3" => {
            LogisticsLook::Chest
        }
        "tank_blast" => LogisticsLook::Tank,
        "inline_filter" | "inline_regulator" | "inline_splitter" | "inline_recipe_filter" => {
            LogisticsLook::Inline
        }
        // 单向管：与物品管同形，方向由流向箭头给出。
        "pipe_check" => LogisticsLook::Pipe,
        _ => LogisticsLook::Shell,
    }
}

/// 把物流方块追加到方块表末尾，返回新登记的编号。表里已有的同名方块跳过。
pub fn register_logistics_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    register_where(reg, |_| true)
}

/// 只登记键名满足 `wanted` 的物流方块，定义与 [`register_logistics_blocks`] 相同。
pub fn register_where(
    reg: &mut Registry,
    wanted: impl Fn(&str) -> bool,
) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for b in logistics_blocks() {
        if !wanted(&b.key) || reg.lookup(&b.id).is_some() {
            continue;
        }
        let mut def: BlockDef = match b.look {
            LogisticsLook::Chest | LogisticsLook::Inline => {
                slots.solid(&b.id, TextureLayout::Faced)?
            }
            LogisticsLook::Tank => slots.solid(&b.id, TextureLayout::Capped)?,
            LogisticsLook::Part | LogisticsLook::Shell => {
                slots.solid(&b.id, TextureLayout::Cube)?
            }
            LogisticsLook::Pipe | LogisticsLook::Fork | LogisticsLook::Sorter => {
                let mut d = slots.solid(&b.id, TextureLayout::Cube)?;
                // 与同档标准物品管一致：细连接件，选得中，不遮挡邻格。
                d.opaque = false;
                d
            }
        };
        // 筛管开名单窗口，限量管右键换档，所以这两个单块管件可用；普通管不可用。
        def.usable = matches!(
            b.look,
            LogisticsLook::Chest
                | LogisticsLook::Tank
                | LogisticsLook::Part
                | LogisticsLook::Sorter
        ) || matches!(
            b.key.as_str(),
            "pipe_filter"
                | "pipe_limiter"
                | "disposal_bin"
                | "disposal_sink"
                | "inline_filter"
                | "inline_regulator"
                | "inline_splitter"
        );
        ids.push(if b.look == LogisticsLook::Inline {
            reg.register_stateful(def, StateKind::Facing6)?
        } else {
            reg.register(def)?
        });
    }
    Ok(ids)
}
