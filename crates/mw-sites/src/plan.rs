//! 五级分层网格与候选站点生成。
//!
//! 全部坐标通过 `div_euclid` / `rem_euclid` 映射到整数单元，
//! 候选位置与优先级散列由 `mw_worldgen::hash::hash3_versioned` 确定性生成。

pub use crate::metrics::{
    sample_metrics, Dir4, ExclusionSet, SiteMetrics, KEEP_CLEAR, OVERRIDE_PAD, SNOW_LINE,
};
use mw_worldgen::hash::{below, hash3_versioned};

/// 当前站点规划算法版本号（改动布局或频率时递增）。
pub const SITE_VERSION: u32 = 1;
/// 站点包围盒默认安全外扩边距（格）。
pub const DEFAULT_PAD: i64 = 4;
/// 远景高塔与活态村庄的最小中心间距（格）。
pub const TOWER_VILLAGE_MIN_DIST: i64 = 64;

/// 宏规划层级，数值越小优先级越高（严格无环：`0 → 1A → 1B → 2 → 3`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// Tier 0：奇观与跨维度遗构（`cell = 2048`）。
    Wonder = 0,
    /// Tier 1A：活态村庄与聚落（`cell = 512`）。
    Village = 1,
    /// Tier 1B：远景高塔与桥楼（`cell = 384`）。
    Tower = 2,
    /// Tier 2：立体地牢与大型遗迹（`cell = 256`）。
    Dungeon = 3,
    /// Tier 3：小屋、前哨与微点（`cell = 128`）。
    Outpost = 4,
}

impl Tier {
    /// 全部层级，严格按优先级从高到低排列。
    pub const ALL: [Tier; 5] = [
        Tier::Wonder,
        Tier::Village,
        Tier::Tower,
        Tier::Dungeon,
        Tier::Outpost,
    ];

    /// 返回该层级的静态网格规格。
    pub const fn spec(self) -> TierSpec {
        TIER_SPECS[self as usize]
    }
}

/// 单个宏规划层级的静态网格与间距规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TierSpec {
    /// 层级标识。
    pub tier: Tier,
    /// 单元格边长（格）。
    pub cell: i64,
    /// 单元内边界留白（格），保证抖动中心距边缘至少 `margin`。
    pub margin: i64,
    /// 单体最大水平半径 `R_max`（格）。
    pub max_radius: i64,
    /// 同级最小中心距 `min_dist`（格）。
    pub min_dist: i64,
    /// 安全外扩边距 `pad`（格），用于 `AABB_pad` 无重叠判定。
    pub pad: i64,
    /// 候选出现千分率。
    pub present_permille: u64,
    /// 散列用途盐值。
    pub salt: u32,
}

/// 五个层级的静态规格表。
pub const TIER_SPECS: [TierSpec; 5] = [
    TierSpec {
        tier: Tier::Wonder,
        cell: 2048,
        margin: 200,
        max_radius: 128,
        min_dist: 1400,
        pad: DEFAULT_PAD,
        present_permille: 600,
        salt: 0x5354_0000,
    },
    TierSpec {
        tier: Tier::Village,
        cell: 512,
        margin: 64,
        max_radius: 64,
        min_dist: 384,
        pad: DEFAULT_PAD,
        present_permille: 700,
        salt: 0x5354_1000,
    },
    TierSpec {
        tier: Tier::Tower,
        cell: 384,
        margin: 48,
        max_radius: 40,
        min_dist: 200,
        pad: DEFAULT_PAD,
        present_permille: 550,
        salt: 0x5354_1800,
    },
    TierSpec {
        tier: Tier::Dungeon,
        cell: 256,
        margin: 48,
        max_radius: 48,
        min_dist: 140,
        pad: DEFAULT_PAD,
        present_permille: 450,
        salt: 0x5354_2000,
    },
    TierSpec {
        tier: Tier::Outpost,
        cell: 128,
        margin: 20,
        max_radius: 16,
        min_dist: 72,
        pad: DEFAULT_PAD,
        present_permille: 400,
        salt: 0x5354_3000,
    },
];

/// 单个单元内未经裁决的原始候选站点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteCandidate {
    /// 稳定 64 位站点标识。
    pub id: u64,
    /// 所属层级。
    pub tier: Tier,
    /// 单元坐标 `(cx, cz)`。
    pub cell: [i64; 2],
    /// 水平中心坐标 `(x, z)`。
    pub center: [i64; 2],
    /// 站点水平半径（`<= tier.spec().max_radius`）。
    pub radius: i64,
    /// 同级优先散列值（数值越大优先级越高）。
    pub priority_hash: u64,
    /// 原型编号（供后续阶段与远景摘要使用）。
    pub archetype: u16,
}

impl SiteCandidate {
    /// 计算带安全外扩 `pad` 的水平包围盒 `[min_x, min_z, max_x, max_z]`。
    pub fn padded_xz(&self) -> [i64; 4] {
        let reach = self.radius + self.tier.spec().pad;
        [
            self.center[0].saturating_sub(reach),
            self.center[1].saturating_sub(reach),
            self.center[0].saturating_add(reach),
            self.center[1].saturating_add(reach),
        ]
    }
}

/// 生成单元 `(cx, cz)` 在指定层级的候选；未命中出现率时返回 `None`。
pub fn candidate_in_cell(seed: i64, tier: Tier, cx: i64, cz: i64) -> Option<SiteCandidate> {
    let spec = tier.spec();
    let roll = |slot: u32, n: u64| {
        below(
            hash3_versioned(SITE_VERSION, seed, spec.salt + slot, cx, 0, cz),
            n,
        )
    };
    if roll(0, 1000) >= spec.present_permille {
        return None;
    }
    let span = (spec.cell - 2 * spec.margin).max(1) as u64;
    let x = cx
        .checked_mul(spec.cell)?
        .checked_add(spec.margin + roll(1, span) as i64)?;
    let z = cz
        .checked_mul(spec.cell)?
        .checked_add(spec.margin + roll(2, span) as i64)?;
    let priority_hash = hash3_versioned(SITE_VERSION, seed, spec.salt + 3, cx, 0, cz);
    let id = hash3_versioned(SITE_VERSION, seed, spec.salt + 4, cx, 0, cz);
    let archetype = below(
        hash3_versioned(SITE_VERSION, seed, spec.salt + 5, cx, 0, cz),
        4,
    ) as u16;
    Some(SiteCandidate {
        id,
        tier,
        cell: [cx, cz],
        center: [x, z],
        radius: spec.max_radius,
        priority_hash,
        archetype,
    })
}
