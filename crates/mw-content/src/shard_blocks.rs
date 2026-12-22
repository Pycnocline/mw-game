//! 工业与电力分片里的机器壳方块：登记为占位外观的实心方块，并给出对应的放置物品键。
//!
//! 只取 `industry-` 与 `power-` 分组里的 `block` 条目，不含 `world-`、`logistics-` 的
//! 地形与区域类，也不含带 `placement` 字段的露头。外观沿用资源包已有的四套机器贴图。
//! 登记顺序为分组顺序、组内条目顺序；调用方应把它放在现有全部方块之后，旧编号不变。
//! 方块与物品同名（去掉 `base:`），与单机的放置、拆除对应规则一致。

use std::collections::BTreeSet;

use mw_items::DataError;
use mw_world::{BlockId, BlockRegistry, Registry, TextureLayout};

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
/// 表里已有的同名方块跳过，不改动。每个方块各占三个逻辑纹理槽，接在现有最高槽之后，
/// 资源包可以逐个换贴图；像素相同的贴图由渲染器合并，不多占显存。
pub fn register_shell_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let shells = shell_blocks().map_err(|e| e.0)?;
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for s in shells {
        if reg.lookup(&s.id).is_some() {
            continue;
        }
        let mut def = slots.solid(&s.id, TextureLayout::Faced)?;
        def.usable = true;
        // 观察窗是透明的：不挡邻格的面，也不挡光之外的视线，能看见窗后部件的发光。
        if CLEAR_SHELLS.contains(&s.key.as_str()) {
            def.opaque = false;
        }
        if let Some((_, level, color)) = HOT_BLOCKS.iter().find(|h| h.0 == s.key) {
            def.emission = *level;
            def.emission_color = *color;
        }
        ids.push(mw_machine::machine_bodies::register_machine(reg, def)?);
    }
    // 整体模型的整板外观：只在网格里充当贴图，世界里不放、物品栏里没有（见 `mw_world::model`）。
    for name in [PLATE_BLOCK, PLATE_BRICK_BLOCK] {
        if reg.lookup(name).is_none() {
            let mut def = slots.solid("plate", TextureLayout::Cube)?;
            def.name = name.to_owned();
            ids.push(reg.register(def)?);
        }
    }
    Ok(ids)
}

/// 看得穿的外壳方块（不带 `base:`）。
const CLEAR_SHELLS: [&str; 4] = [
    "shell_window",
    "plant_window_band",
    "plant_truss",
    "plant_glass",
];

/// 本身就发光的钢坯：键、亮度、颜色；与 `tools/pack_factory_shell.py` 的 `FACTORY_LIGHT` 一致。
const HOT_BLOCKS: [(&str, u8, [u8; 3]); 2] = [
    ("hot_steel", 13, [255, 138, 44]),
    ("cooling_steel", 5, [224, 82, 42]),
];

/// 整体模型的整板外观方块（只给网格当贴图用）。
pub const PLATE_BLOCK: &str = "base:plate_casing";

/// 窑砖的整板外观方块：暖色砖面，同样只给网格当贴图用。
pub const PLATE_BRICK_BLOCK: &str = "base:plate_brick";

/// 成形后合并成整板的窑砖方块名前缀（不带 `base:`），板用 [`PLATE_BRICK_BLOCK`]。
pub const BRICK_PREFIXES: [&str; 1] = ["kiln_brick"];

/// 成形后合并成整板的外壳方块名前缀（不带 `base:`）；与 `tools/pack_plant_parts.py` 的 `CASING_PREFIXES` 一致。
pub const CASING_PREFIXES: [&str; 4] = [
    "shell_t",
    "fission_core_casing",
    "enriched_reactor_casing",
    "incinerator_large_liner",
];

/// 设备部件里有发光变体的方块（不带 `base:`）：焚烧炉、裂变堆芯、聚变环、池式大堆芯、乏燃料水池、干式贮存场、整机汽轮机组的
/// 控制器，以及聚变环的环体段与池式大堆芯的燃料格架。
/// 变体按 [`mw_world::glow`] 的命名约定登记，设备成形与运转时由宿主换上。
///
/// 汽轮机、富集堆、等离子涡轮的控制器同时是工场机器（装叶轮、收流体）：变体在工场的登记表里是本名的别名
/// （`mw_machine::Factory::alias_block`），换外观不算机器变化，机器里的东西留着。
pub const GLOW_PARTS: [&str; 28] = [
    "incinerator_large_controller_t3",
    "turbine_controller_t3",
    "enriched_reactor_controller_t4",
    "plasma_turbine_controller_t5",
    "fission_core_controller_t3",
    "fusion_ring_controller_t5",
    "fusion_ring_controller_t6",
    "fusion_ring_controller_t7",
    "fusion_ring_segment_t5",
    "fusion_ring_segment_t6",
    "fusion_ring_segment_t7",
    "pool_core_controller_t6",
    "pool_core_grid_t6",
    "grand_turbine_controller_t6",
    "fuel_basin_controller_t6",
    "dry_store_controller_t6",
    "kiln_ctrl",
    "smelter_chamber",
    "smelter_controller_t1",
    "smelter_controller_t2",
    "smelter_controller_t3",
    "smelter_controller_t4",
    "smelter_controller_t5",
    "smelter_controller_t6",
    "smelter_controller_t7",
    "alarm_lamp",
    "alarm_horn",
    "info_screen",
];

/// 给 [`GLOW_PARTS`] 里已登记的方块追加 `_ready`、`_lit` 两个发光变体，返回新登记的编号。
///
/// 变体的形状与可交互性照抄本名，发光和贴图是自己的：渲染器一个纹理槽只画一张图，共用槽就只看得到本名的贴图，
/// 所以每个变体另占三个槽，各面的分法和本名一样。
/// 已有同名变体的跳过；调用方应在 [`register_shell_blocks`] 之后调用，旧编号不变。
pub fn register_glow_twins(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    use mw_world::glow::{LIT_SUFFIX, READY_SUFFIX};
    let mut ids = Vec::new();
    let mut slots = reg.texture_slots();
    for key in GLOW_PARTS {
        let name = format!("base:{key}");
        let Some(base) = reg.lookup(&name).and_then(|id| reg.def(id).cloned()) else {
            continue;
        };
        let grid = key.starts_with("pool_core_grid");
        let screen = key == "info_screen";
        let light = if grid {
            // 池水会吸光，格架要够亮，蓝光才照得到水面。
            14
        } else if key.contains("segment") || key.starts_with("alarm_") {
            9
        } else if screen {
            5
        } else {
            4
        };
        // 信息屏的待机是“那台设备停着”，要一眼看得见。
        let ready = if screen { 4 } else { 2 };
        for (suffix, emission) in [(READY_SUFFIX, ready), (LIT_SUFFIX, light)] {
            let twin = format!("{name}{suffix}");
            if reg.lookup(&twin).is_some() {
                continue;
            }
            let mut def = base.clone();
            let own = slots.solid(&twin, TextureLayout::Faced)?.textures;
            def.textures = own_faces(base.textures, [own[0], own[2], own[4]]);
            def.name = twin;
            def.emission = emission;
            def.emission_color = if grid || key.contains("segment") {
                [88, 200, 255]
            } else if screen && suffix == READY_SUFFIX {
                [255, 184, 74]
            } else {
                [126, 240, 255]
            };
            ids.push(reg.register(def)?);
        }
    }
    Ok(ids)
}

/// 把 `faces` 里的各个槽依次换成 `own` 里的，原来同槽的面仍同槽。
fn own_faces(faces: [u32; 6], own: [u32; 3]) -> [u32; 6] {
    let mut seen: Vec<u32> = Vec::new();
    faces.map(|slot| {
        let i = seen.iter().position(|s| *s == slot).unwrap_or_else(|| {
            seen.push(slot);
            seen.len() - 1
        });
        // 多于三种图的方块没有变体会用到，多出来的并进最后一个槽。
        own[i.min(own.len() - 1)]
    })
}
