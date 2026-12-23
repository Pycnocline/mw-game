//! 环境共鸣阵扫描：有界 323 格立方扫描、方块基名归并、多样性封顶与 6 谱系千分比权重。

use crate::rng::fnv1a64;
use crate::types::Lineage;
use std::collections::BTreeMap;

/// 水平扫描半径：`dx, dz ∈ [-4, 4]`。
pub const SCAN_RADIUS_XZ: i32 = 4;
/// 垂直扫描下界。
pub const SCAN_DY_MIN: i32 = -1;
/// 垂直扫描上界。
pub const SCAN_DY_MAX: i32 = 2;
/// 排除原点后的总扫描格数：`9 * 9 * 4 - 1 = 323`。
pub const SCAN_CELL_COUNT: usize = 323;
/// 同种触媒方块基名最多计入的块数。
pub const COUNT_CAP: u32 = 4;

/// 单种触媒方块在共鸣阵中的统计明细。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalystStat {
    /// 归并后的方块基名。
    pub block: &'static str,
    /// 所属共鸣谱系。
    pub lineage: Lineage,
    /// 单块能量。
    pub unit_power: u32,
    /// 扫描范围内的原始数量。
    pub raw_count: u32,
    /// 经 [`COUNT_CAP`] 封顶后的计入数量。
    pub counted: u32,
    /// 贡献的总能量（`counted * unit_power`）。
    pub power: u32,
}

/// 一次环境共鸣阵扫描的确定性结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResonanceSummary {
    /// 各计入触媒的能量总和 `P`。
    pub total_power: u32,
    /// 共鸣阶位（1 / 2 / 3）。
    pub tier: u8,
    /// 6 大谱系各自的能量总和。
    pub lineage_power: [u32; 6],
    /// 6 大谱系千分比权重（总和恒为 `1000`；零功率谱系严格为 `0`）。
    pub weights_permille: [u32; 6],
    /// 按基名升序排列的触媒明细。
    pub catalysts: Vec<CatalystStat>,
    /// 是否解锁“禁忌冒险”路线（深渊权重 `>= 150‰` 或处于 3 阶阵）。
    pub forbidden_unlocked: bool,
    /// 供候选池种子使用的确定性哈希。
    pub hash: u64,
}

/// 归并世界方块名，剥离 `base:` 前缀、状态变体、发光/工作后缀与篝火火色后缀。
pub fn normalize_block_base(raw: &str) -> &str {
    let name = raw.strip_prefix("base:").unwrap_or(raw);
    let name = name.split_once(':').map_or(name, |(base, _)| base);
    let name = match name {
        "signal_delay_2" | "signal_delay_4" | "signal_delay_8" => "signal_delay",
        "signal_gate_xor" => "signal_gate",
        "signal_compare_subtract" => "signal_compare",
        other => other,
    };
    let name = name
        .strip_suffix("_on")
        .or_else(|| name.strip_suffix("_busy"))
        .or_else(|| name.strip_suffix("_open"))
        .or_else(|| name.strip_suffix("_lit"))
        .or_else(|| name.strip_suffix("_ready"))
        .unwrap_or(name);
    if matches!(
        name,
        "campfire_copper" | "campfire_tin" | "campfire_zinc" | "campfire_iron" | "campfire_nickel"
    ) {
        return "campfire";
    }
    name
}

/// 查询世界方块名对应的共鸣触媒基名、谱系与单块能量。
pub fn catalyst_entry(raw_block_name: &str) -> Option<(&'static str, Lineage, u32)> {
    let base = normalize_block_base(raw_block_name);
    let info = match base {
        // 典籍
        "archive_shelf" => ("archive_shelf", Lineage::Archive, 3),
        "bronze_bell" => ("bronze_bell", Lineage::Archive, 2),
        "table" => ("table", Lineage::Archive, 1),
        "chair" => ("chair", Lineage::Archive, 1),
        "planks" | "plank" => ("planks", Lineage::Archive, 1),
        // 晶矿
        "specialty_red_crystal" => ("specialty_red_crystal", Lineage::Crystal, 3),
        "ore_tungsten" => ("ore_tungsten", Lineage::Crystal, 3),
        "ore_quartz" => ("ore_quartz", Lineage::Crystal, 2),
        "iron_block" => ("iron_block", Lineage::Crystal, 2),
        "copper_block" => ("copper_block", Lineage::Crystal, 1),
        // 炉火
        "casting_bed" => ("casting_bed", Lineage::Hearth, 3),
        "furnace" => ("furnace", Lineage::Hearth, 2),
        "ore_sulfur" => ("ore_sulfur", Lineage::Hearth, 2),
        "coal_block" => ("coal_block", Lineage::Hearth, 2),
        "campfire" => ("campfire", Lineage::Hearth, 1),
        // 自然
        "specialty_frost_moss" => ("specialty_frost_moss", Lineage::Sylvan, 3),
        "specialty_resin_vine" => ("specialty_resin_vine", Lineage::Sylvan, 3),
        "glow_fern" => ("glow_fern", Lineage::Sylvan, 2),
        "spore_bulb" => ("spore_bulb", Lineage::Sylvan, 2),
        "lavender" => ("lavender", Lineage::Sylvan, 1),
        "moss_stone" => ("moss_stone", Lineage::Sylvan, 1),
        // 信号
        "signal_chip" => ("signal_chip", Lineage::Signal, 3),
        "signal_gate" => ("signal_gate", Lineage::Signal, 2),
        "crafter" => ("crafter", Lineage::Signal, 2),
        "hopper" => ("hopper", Lineage::Signal, 2),
        "signal_lamp" => ("signal_lamp", Lineage::Signal, 1),
        "signal_wire" => ("signal_wire", Lineage::Signal, 1),
        // 深渊
        "volcanic_glass" => ("volcanic_glass", Lineage::Abyssal, 3),
        "permafrost" => ("permafrost", Lineage::Abyssal, 2),
        "deep_stone" => ("deep_stone", Lineage::Abyssal, 2),
        "cooled_basalt" => ("cooled_basalt", Lineage::Abyssal, 1),
        "ice" => ("ice", Lineage::Abyssal, 1),
        "glass" => ("glass", Lineage::Abyssal, 1),
        _ => return None,
    };
    Some(info)
}

/// 查询世界方块名对应的谱系与单块能量。
pub fn catalyst_info(raw_block_name: &str) -> Option<(Lineage, u32)> {
    catalyst_entry(raw_block_name).map(|(_, l, p)| (l, p))
}

fn compute_weights(lineage_power: [u32; 6], total_power: u32) -> [u32; 6] {
    if total_power == 0 {
        return [170, 166, 166, 166, 166, 166];
    }
    let mut weights = [0u32; 6];
    let mut sum = 0u32;
    for l in Lineage::ALL {
        let idx = l.index();
        let w = (u64::from(lineage_power[idx]) * 1000 / u64::from(total_power)) as u32;
        weights[idx] = w;
        sum += w;
    }
    let mut rem = 1000u32.saturating_sub(sum);
    for l in Lineage::ALL {
        if rem == 0 {
            break;
        }
        let idx = l.index();
        if lineage_power[idx] > 0 {
            weights[idx] += 1;
            rem -= 1;
        }
    }
    weights
}

/// 按相对偏移 `[dx, dy, dz]` 扫描铭刻台周围 323 格，返回共鸣阵汇总。
///
/// 采样顺序固定，与世界读取实现无关。
pub fn scan_resonance<S, F>(mut sample: F) -> ResonanceSummary
where
    S: AsRef<str>,
    F: FnMut([i32; 3]) -> Option<S>,
{
    let mut counts: BTreeMap<&'static str, (Lineage, u32, u32)> = BTreeMap::new();
    for dy in SCAN_DY_MIN..=SCAN_DY_MAX {
        for dz in -SCAN_RADIUS_XZ..=SCAN_RADIUS_XZ {
            for dx in -SCAN_RADIUS_XZ..=SCAN_RADIUS_XZ {
                if dx == 0 && dy == 0 && dz == 0 {
                    continue;
                }
                let Some(name) = sample([dx, dy, dz]) else {
                    continue;
                };
                if let Some((base, lineage, unit_power)) = catalyst_entry(name.as_ref()) {
                    let entry = counts.entry(base).or_insert((lineage, unit_power, 0));
                    entry.2 = entry.2.saturating_add(1);
                }
            }
        }
    }

    let mut lineage_power = [0u32; 6];
    let mut total_power = 0u32;
    let mut catalysts = Vec::with_capacity(counts.len());
    for (block, (lineage, unit_power, raw_count)) in counts {
        let counted = raw_count.min(COUNT_CAP);
        let power = counted.saturating_mul(unit_power);
        lineage_power[lineage.index()] = lineage_power[lineage.index()].saturating_add(power);
        total_power = total_power.saturating_add(power);
        catalysts.push(CatalystStat {
            block,
            lineage,
            unit_power,
            raw_count,
            counted,
            power,
        });
    }

    let tier = match total_power {
        0..=11 => 1,
        12..=27 => 2,
        _ => 3,
    };
    let weights_permille = compute_weights(lineage_power, total_power);
    let forbidden_unlocked =
        (total_power > 0 && weights_permille[Lineage::Abyssal.index()] >= 150) || tier >= 3;

    let mut hash = fnv1a64(b"mw-enchant-resonance-v1");
    hash ^= u64::from(total_power);
    hash = hash.wrapping_mul(0x100000001b3);
    for c in &catalysts {
        hash ^= fnv1a64(c.block.as_bytes());
        hash = hash.wrapping_mul(0x100000001b3);
        hash ^= u64::from(c.counted);
        hash = hash.wrapping_mul(0x100000001b3);
    }

    ResonanceSummary {
        total_power,
        tier,
        lineage_power,
        weights_permille,
        catalysts,
        forbidden_unlocked,
        hash,
    }
}
