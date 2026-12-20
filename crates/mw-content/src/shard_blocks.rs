//! 工业与电力分片里的机器壳方块：登记为占位外观的实心方块，并给出对应的放置物品键。
//!
//! 只取 `industry-` 与 `power-` 分组里的 `block` 条目，不含 `world-`、`logistics-` 的
//! 地形与区域类，也不含带 `placement` 字段的露头。外观沿用资源包已有的四套机器贴图。
//! 登记顺序为分组顺序、组内条目顺序；调用方应把它放在现有全部方块之后，旧编号不变。
//! 方块与物品同名（去掉 `base:`），与单机的放置、拆除对应规则一致。

use std::collections::BTreeSet;

use mw_items::DataError;
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry, TextureLayout};

use crate::shard::load_shard;
use crate::shard_items::{item_key, INDUSTRY_GROUPS};

/// 占位外观的四种机器壳，对应资源包已有的贴图组。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShellLook {
    /// 加工设备与控制器，用装配机贴图。
    Processing,
    /// 发电设备，用发电机贴图。
    Generator,
    /// 储能与抽蓄设备，用电池贴图。
    Storage,
    /// 结构件、端口与外壳，用冷却架贴图。
    Structure,
}

impl ShellLook {
    /// 资源包 `textures/block/` 下的贴图组名，前缀加 `_front`、`_side`、`_top`。
    pub const fn texture_set(self) -> &'static str {
        match self {
            Self::Processing => "assembler",
            Self::Generator => "generator",
            Self::Storage => "battery",
            Self::Structure => "cooling_rack",
        }
    }

    /// 按分组名决定外观。
    pub fn of_group(group: &str) -> Self {
        if group.starts_with("industry-structures") {
            Self::Structure
        } else if group.starts_with("industry-") {
            Self::Processing
        } else if matches!(group, "power-energy-storage" | "power-pumped-storage") {
            Self::Storage
        } else {
            Self::Generator
        }
    }
}

/// 一个待登记的机器壳。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellBlock {
    /// 分片标识，如 `base:crusher_t2`。
    pub id: String,
    /// 去掉前缀的键，同时是放置物品键。
    pub key: String,
    /// 占位外观。
    pub look: ShellLook,
}

/// 读取内置分组里全部机器壳，按登记顺序排列。
pub fn shell_blocks() -> Result<Vec<ShellBlock>, DataError> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for g in INDUSTRY_GROUPS {
        if !(g.name.starts_with("industry-") || g.name.starts_with("power-")) {
            continue;
        }
        let shard = load_shard(g.json).map_err(|e| DataError(format!("{}: {e}", g.name)))?;
        for e in shard.entries.iter().filter(|e| e.kind == "block") {
            if e.fields.contains_key("placement") || !seen.insert(e.id.clone()) {
                continue;
            }
            out.push(ShellBlock {
                id: e.id.clone(),
                key: item_key(&e.id).to_owned(),
                look: ShellLook::of_group(g.name),
            });
        }
    }
    Ok(out)
}

/// 把机器壳追加到方块表末尾，返回新登记的编号。
///
/// 表里已有的同名方块跳过，不改动。四套外观各占三个逻辑纹理槽，接在现有最高槽之后。
pub fn register_shell_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let shells = shell_blocks().map_err(|e| e.0)?;
    let mut slots = reg.texture_slots();
    let mut looks = std::collections::BTreeMap::new();
    for look in [
        ShellLook::Processing,
        ShellLook::Generator,
        ShellLook::Storage,
        ShellLook::Structure,
    ] {
        looks.insert(look, slots.solid("shell", TextureLayout::Faced)?);
    }
    let mut ids = Vec::new();
    for s in shells {
        if reg.lookup(&s.id).is_some() {
            continue;
        }
        let mut def: BlockDef = looks[&s.look].clone();
        def.name = s.id;
        def.usable = true;
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}
