//! 地貌带内容组后期条目（world-biome-catalog-later）：镰刀 3×3 割取、地貌带罗盘、地貌带图鉴、
//! 硬土层、四种树苗对应的原木与六种地貌带植物。全程整数、纯函数。
use crate::climate::{tiers_of, Biome};

/// 割取目标的类别：镰刀只处理植物特产与芦苇，晶簇类不受影响。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cuttable {
    /// 植物类特产。
    PlantSpecialty,
    /// 芦苇。
    Reed,
    /// 晶簇类特产（不可割）。
    CrystalCluster,
    /// 其他方块。
    Other,
}

/// 镰刀一次割取的范围：以点击格为中心的 3 × 3（同一水平面）。
pub fn sickle_area(center: [i64; 3]) -> Vec<[i64; 3]> {
    let mut out = Vec::with_capacity(9);
    for dx in -1..=1 {
        for dz in -1..=1 {
            out.push([center[0] + dx, center[1], center[2] + dz]);
        }
    }
    out
}

/// 从范围内挑出真正会被割取的格：只收植物特产与芦苇，返回对应下标。
pub fn sickle_cut(kinds: &[Cuttable]) -> Vec<usize> {
    kinds
        .iter()
        .enumerate()
        .filter(|(_, k)| matches!(k, Cuttable::PlantSpecialty | Cuttable::Reed))
        .map(|(i, _)| i)
        .collect()
}

/// 暂定：每次使用的损耗点数，档位 0、1、2 为 4、2、1（档位越高越不易损耗）；档位越界返回 `None`。
pub fn sickle_wear(tier: u8) -> Option<u32> {
    [4, 2, 1].get(usize::from(tier)).copied()
}

/// 地貌带罗盘：从候选位置里选水平距离平方最近的一处；没有候选时不指向。
pub fn compass_target(from: [i64; 2], candidates: &[[i64; 2]]) -> Option<[i64; 2]> {
    candidates.iter().copied().min_by_key(|c| {
        (
            (c[0] - from[0]).pow(2) + (c[1] - from[1]).pow(2),
            c[0],
            c[1],
        )
    })
}

/// 罗盘指向：找不到该带时，若保底检查给出了方向则回退到该方向。
pub fn compass_point(
    from: [i64; 2],
    candidates: &[[i64; 2]],
    guarantee_dir: Option<[i64; 2]>,
) -> Option<[i64; 2]> {
    compass_target(from, candidates).or(guarantee_dir)
}

/// 图鉴里一个地貌带的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideRow {
    /// 地貌带。
    pub biome: Biome,
    /// 气候格（温度档，湿度档）：未发现时也显示。
    pub climate: Vec<(usize, usize)>,
    /// 特产清单：未发现时为 `None`。
    pub specialties: Option<Vec<String>>,
    /// 是否已发现。
    pub discovered: bool,
}

/// 生成图鉴：列出全部地貌带；未发现的只给气候格，已发现的附带特产。
pub fn guide(
    all: &[Biome],
    discovered: &dyn Fn(Biome) -> bool,
    specialties: &dyn Fn(Biome) -> Vec<String>,
) -> Vec<GuideRow> {
    all.iter()
        .map(|&b| {
            let d = discovered(b);
            GuideRow {
                biome: b,
                climate: tiers_of(b),
                specialties: d.then(|| specialties(b)),
                discovered: d,
            }
        })
        .collect()
}

/// 硬土层出现在哪些地貌带的地表下：干草原与赤砂带。
pub const fn has_hardpan(b: Biome) -> bool {
    matches!(b, Biome::Scrub | Biome::RedSand)
}

/// 硬土层破碎后的掉落：泥土。
pub const HARDPAN_DROP: &str = "base:dirt";
/// 暂定：硬土层相对普通泥土的挖掘耗时倍数（“挖掘较慢”未给数值）。
pub const HARDPAN_SLOWDOWN: u32 = 2;

/// 树苗对应的原木：橡树对应基础原木，其余对应三种地貌带原木；未知返回 `None`。
pub fn sapling_log(sapling: &str) -> Option<&'static str> {
    match sapling {
        "base:sapling_oak" => Some("base:log"),
        "base:sapling_birch" => Some("base:log_birch"),
        "base:sapling_pine" => Some("base:log_pine"),
        "base:sapling_steam" => Some("base:log_steam"),
        _ => None,
    }
}

/// 暂定映射：六种地貌带植物各对应的地貌带，帮玩家从地表认出地貌带。
pub fn flora_biome(flora: &str) -> Option<Biome> {
    match flora {
        "base:flora_meadow" => Some(Biome::Meadow),
        "base:flora_heath" => Some(Biome::Highland),
        "base:flora_marsh" => Some(Biome::Wetland),
        "base:flora_dune" => Some(Biome::RedSand),
        "base:flora_frost" => Some(Biome::Tundra),
        "base:flora_steam" => Some(Biome::SteamForest),
        _ => None,
    }
}
