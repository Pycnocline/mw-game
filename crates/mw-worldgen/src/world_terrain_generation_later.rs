//! 地形生成内容组后期条目（world-terrain-generation-later）：岩块切锯、泥浆、溶洞与崖壁地貌、
//! 水岸与林地植被、地标岩、洞内光源、条带岩与水生植物。全程整数、纯函数，生成位置由调用方给出环境判定。

/// 岩层深度带：切锯等级与条带岩按它判定。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DepthBand {
    /// 浅层岩。
    Shallow,
    /// 中层岩。
    Mid,
    /// 深层岩。
    Deep,
}

/// 岩块切锯 `tier`（1 至 3）能否完整采下该深度带的岩体：一、二、三级分别能切浅、中、深层。
pub const fn saw_can_cut(tier: u8, band: DepthBand) -> bool {
    tier >= 1 && (band as u8) < tier
}

/// 切锯采下的掉落：能切时得整块岩体（不碎成碎石），否则交给普通采掘（`None`）。
pub fn saw_drop(tier: u8, band: DepthBand, block: &str) -> Option<String> {
    saw_can_cut(tier, band).then(|| block.to_owned())
}

/// 暂定：泥浆行走速度的千分比（600 即 60%）；不致伤、不会困住。
pub const MUD_SPEED_PERMILLE: u32 = 600;
/// 泥浆挖起的掉落：黏土（黏土的第二个来源）。
pub const MUD_DROP: &str = "base:clay";
/// 峭岩挖起的掉落：岩块。
pub const CRAG_DROP: &str = "base:stone";

/// 泥浆的行走速度：基础速度（整数，如毫格每秒）按千分比缩放，向下取整。
pub fn mud_speed(base: u32) -> u32 {
    (u64::from(base) * u64::from(MUD_SPEED_PERMILLE) / 1000) as u32
}

/// 泥浆是否会伤害或困住玩家：都不会。
pub const MUD_HURTS: bool = false;
/// 泥浆是否困住玩家：不会。
pub const MUD_TRAPS: bool = false;

/// 泥浆只出现在湿地的低洼地表。
pub const fn mud_allowed(wetland: bool, low_lying: bool) -> bool {
    wetland && low_lying
}

/// 溶洞里的石柱类型：地面是石笋，顶部是钟乳石；两者成对出现，标示洞穴走向。
pub const fn cave_column(on_floor: bool) -> &'static str {
    if on_floor {
        "base:stalagmite"
    } else {
        "base:stalactite"
    }
}

/// 成对生成：一根石笋对应一根钟乳石，数量相同。
pub const fn column_pairs(stalagmites: u32, stalactites: u32) -> bool {
    stalagmites == stalactites
}

/// 崖壁与峡谷壁用峭岩做外观层，其余地表不用。
pub const fn crag_allowed(cliff_or_canyon_wall: bool) -> bool {
    cliff_or_canyon_wall
}

/// 水岸与林地植被的生长环境。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site {
    /// 水深（格）；0 表示不在水里。
    pub water_depth: u8,
    /// 是否在河岸（紧邻水面的岸边）。
    pub shore: bool,
    /// 是否在成熟林地的地面。
    pub mature_forest: bool,
}

/// 暂定：浅水不超过 2 格，深水从 3 格起。
pub const SHALLOW_MAX: u8 = 2;

/// 香蒲：浅水河岸。
pub const fn cattail_ok(s: &Site) -> bool {
    s.shore || (s.water_depth >= 1 && s.water_depth <= SHALLOW_MAX)
}
/// 水下藻：深水。
pub const fn kelp_ok(s: &Site) -> bool {
    s.water_depth > SHALLOW_MAX
}
/// 落叶堆：成熟林地。
pub const fn leaf_pile_ok(s: &Site) -> bool {
    s.mature_forest && s.water_depth == 0
}
/// 睡莲：浅水水面。
pub const fn water_lily_ok(s: &Site) -> bool {
    s.water_depth >= 1 && s.water_depth <= SHALLOW_MAX
}
/// 水草：浅水水底，指示水深与水源（深水不长）。
pub const fn water_weed_ok(s: &Site) -> bool {
    s.water_depth >= 1 && s.water_depth <= SHALLOW_MAX + 1
}

/// 三种大型地标岩。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landmark {
    /// 巨石。
    Boulder,
    /// 石针。
    Spire,
    /// 石拱。
    Arch,
}

/// 地标岩只生成在台地与峡谷。
pub const fn landmark_allowed(mesa: bool, canyon: bool) -> bool {
    mesa || canyon
}
/// 地标岩不可开采。
pub const fn landmark_breakable(_l: Landmark) -> bool {
    false
}

/// 暂定：洞内光源的光照等级（微弱）：洞苔 2、发光菇 4、洞晶 6。
pub fn glow_level(id: &str) -> Option<u8> {
    match id {
        "base:cave_moss" => Some(2),
        "base:glow_mushroom" => Some(4),
        "base:cave_crystal" => Some(6),
        _ => None,
    }
}
/// 洞晶与发光菇可采集带走当照明；洞苔长在内壁，不可带走。洞晶不进配方。
pub fn glow_harvestable(id: &str) -> bool {
    matches!(id, "base:cave_crystal" | "base:glow_mushroom")
}

/// 条带岩只出现在中层岩层，作为中层的外观变种。
pub const fn banded_ok(band: DepthBand) -> bool {
    matches!(band, DepthBand::Mid)
}
