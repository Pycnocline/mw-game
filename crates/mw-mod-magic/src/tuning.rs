//! 魔法宿主的暂定数值，集中在这里，全部待平衡。

/// 一座存储终端最多装的元件数（暂定，待平衡）。
pub const MAX_CELLS: usize = 8;

/// 端口与终端连线的最远距离（格，暂定，待平衡）。
pub const LINK_RANGE: i32 = 64;

/// 转换口、导入口、导出口、供给口各自的罐侧缓冲总容量（谐，暂定，待平衡）。
pub const PORT_BUFFER: u32 = 1_000;

/// 一级注谐台自带的谐罐容量（暂定，待平衡）：取普通谐罐容量。
pub const TABLE_TANK_T1: u32 = mw_magic::magic_infusion_interface::TANK_CAP_NORMAL;
/// 二级注谐台自带的谐罐容量（暂定，待平衡）：取加固谐罐容量，对应“口加管道”的更大缓冲。
pub const TABLE_TANK_T2: u32 = mw_magic::magic_infusion_interface::TANK_CAP_REINFORCED;

/// 每座祭台至多暂存的供奉物种类数（暂定，待平衡）。
pub const MAX_OFFERING_KINDS: usize = 16;

/// 析谐炉排队原料上限（件，暂定，待平衡）。
pub const FURNACE_INPUT_CAP: u32 = 64;

/// 蒸馏器自带的药草容量（束，暂定，待平衡）。
pub const DISTILL_HERB_CAP: u32 = 16;
/// 蒸馏器自带的水箱容量（毫升，暂定，待平衡）。
pub const DISTILL_WATER_CAP_ML: u32 = 1000;

/// 研究台一台最多登记的样本数（暂定，待平衡）。
pub const MAX_SAMPLES: usize = 256;

/// 研究项所需的样本谐谱合计（暂定，待平衡；设计只写“列出缺哪些谐质”，没给数值，按层级递增自定）：（研究项，（谐质，数量）…）。
/// 样本总和不低于需求才可解锁；条目与分片 `magic-essence-research-1` 的研究项一一对应。
pub const RESEARCH_NEEDS: &[(&str, &[(&str, u32)])] = &[
    ("base:research_essence_basic", &[("rigid", 4), ("flow", 4)]),
    (
        "base:research_infusion_basic",
        &[("rigid", 10), ("flow", 6)],
    ),
    ("base:research_field_basic", &[("rigid", 8), ("heat", 4)]),
    ("base:research_network_link", &[("flow", 12), ("tough", 4)]),
    (
        "base:research_automation_arm",
        &[("rigid", 16), ("cast", 6)],
    ),
    ("base:research_node_craft", &[("tough", 12), ("cast", 8)]),
    ("base:research_life_altar", &[("decay", 10), ("flow", 10)]),
    (
        "base:research_ritual_basic",
        &[("heat", 10), ("rigid", 10), ("flow", 10)],
    ),
    ("base:research_alloy", &[("tough", 20), ("cast", 10)]),
    ("base:research_area_adv", &[("rigid", 24), ("flow", 24)]),
    ("base:research_augment", &[("cast", 30), ("tough", 20)]),
    (
        "base:research_corrupt_alloy",
        &[("rust", 20), ("tough", 20)],
    ),
    ("base:research_craft_auto", &[("rigid", 30), ("flow", 20)]),
    ("base:research_distill", &[("heat", 20), ("flow", 16)]),
    (
        "base:research_essence_transport",
        &[("flow", 30), ("rigid", 12)],
    ),
    ("base:research_field_tune", &[("flow", 24), ("heat", 16)]),
    ("base:research_harmony_wood", &[("decay", 16), ("flow", 16)]),
    ("base:research_lattice", &[("rigid", 30), ("tough", 20)]),
    ("base:research_merge_equip", &[("cast", 24), ("rigid", 24)]),
    ("base:research_overcharge", &[("heat", 30), ("cast", 20)]),
    ("base:research_remote_ops", &[("flow", 40), ("cast", 20)]),
    ("base:research_replicate", &[("cast", 40), ("flow", 30)]),
    ("base:research_sigil", &[("flow", 30), ("cast", 20)]),
    ("base:research_small_gen", &[("heat", 24), ("rigid", 16)]),
    ("base:research_tool_adv", &[("rigid", 24), ("tough", 16)]),
    ("base:research_wand_craft", &[("rigid", 20), ("cast", 20)]),
    ("base:research_weaving", &[("silt", 16), ("flow", 16)]),
];

/// 缓转台配方（原方块，新方块）（暂定，待平衡；设计只举了泥土转草地）。
pub const TRANSMUTE_RECIPES: &[(&str, &str)] = &[("base:dirt", "base:grass")];
/// 缓转台最多欠着的周期数（暂定，待平衡）。
pub const TRANSMUTE_OWED_CAP: u32 = 64;

/// 充谐台每种基谐能存多少（暂定，待平衡）：够把一级谐导棒充满两次。
pub const CHARGER_CAP: u32 = 100;

/// 缝纫台最多存的布（暂定）。
pub(crate) const SEWING_CAP: u32 = 64;

/// 富集台最多排的矿石（暂定）。
pub(crate) const ENRICH_CAP: u32 = 64;
