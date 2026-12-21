//! 奖励袋后期组：一至四级奖励袋与掉落表校验、三个掉落组及权重、强化件、装饰掉落表、预览。
//!
//! 全部为整数运算，抽签值由调用方给出，不读墙钟；同样输入得到同样结果。
//! 与既有 [`crate::Issuer`]、[`crate::BagTable`] 配合：本模块只给分组、强化与预览的规则，
//! 不推进随机序列，也不改既有发放与保底计数。

use crate::{
    rng::JUDGE_RANGE, BagId, BagItem, BagTable, DataError, Issuer, GROUP_WEIGHTS, PITY_MISSES,
};
use std::collections::BTreeSet;

/// 奖励袋的等级范围：一至四级。
pub const BAG_TIERS: [u8; 4] = [1, 2, 3, 4];
/// 强化件只能与这一级奖励袋合成。
pub const BOOST_BASE_TIER: u8 = 1;

/// 三个掉落组，按稀有度从低到高。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LootGroup {
    /// 常见，权重 70。
    Common,
    /// 少见，权重 25。
    Uncommon,
    /// 稀有，权重 5。
    Rare,
}

impl LootGroup {
    /// 全部掉落组，下标即 [`BagTable::groups`] 的下标。
    pub const ALL: [LootGroup; 3] = [LootGroup::Common, LootGroup::Uncommon, LootGroup::Rare];

    /// 数据里的键名，即 `base:loot_group_<键名>` 的后缀。
    pub fn key(self) -> &'static str {
        match self {
            LootGroup::Common => "common",
            LootGroup::Uncommon => "uncommon",
            LootGroup::Rare => "rare",
        }
    }

    /// 在 [`BagTable::groups`] 里的下标。
    pub fn index(self) -> usize {
        self as usize
    }

    /// 基础权重：70、25、5。
    pub fn weight(self) -> u32 {
        GROUP_WEIGHTS[self.index()]
    }
}

/// 奖励袋的来源：任务、精英与宝库。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BagSource {
    /// 任务奖励。
    Quest,
    /// 精英生物。
    Elite,
    /// 宝库。
    Vault,
}

impl BagSource {
    /// 全部来源。
    pub const ALL: [BagSource; 3] = [BagSource::Quest, BagSource::Elite, BagSource::Vault];

    /// 数据里的键名。
    pub fn key(self) -> &'static str {
        match self {
            BagSource::Quest => "quest",
            BagSource::Elite => "elite",
            BagSource::Vault => "vault",
        }
    }
}

/// 奖励袋物品标识；等级不在一至四级返回 `None`。
pub fn bag_item_id(tier: u8) -> Option<String> {
    BAG_TIERS
        .contains(&tier)
        .then(|| format!("base:reward_bag_t{tier}"))
}

/// 奖励袋掉落表的数据条目标识；等级不在一至四级返回 `None`。
pub fn bag_table_id(tier: u8) -> Option<String> {
    BAG_TIERS
        .contains(&tier)
        .then(|| format!("base:loot_table_bag_t{tier}"))
}

/// 检查一至四级掉落表：四个等级各一张，每张三组、条目是已注册物品、不含主线必需首件。
pub fn check_bag_tables(
    tables: &[BagTable],
    known: &dyn Fn(&str) -> bool,
    mainline: &dyn Fn(&str) -> bool,
) -> Vec<DataError> {
    let mut errors = Vec::new();
    for tier in BAG_TIERS {
        match tables.iter().filter(|t| t.tier == tier).count() {
            1 => {}
            n => errors.push(DataError(format!(
                "奖励袋等级 {tier} 有 {n} 张掉落表，应为 1 张"
            ))),
        }
    }
    for t in tables {
        errors.extend(crate::validate_table(t, known, mainline));
    }
    errors
}

/// 检查装饰掉落表：非空，只含装饰类与涂料，且都是已注册物品。
pub fn check_decor_table(
    items: &[BagItem],
    known: &dyn Fn(&str) -> bool,
    is_decor_or_dye: &dyn Fn(&str) -> bool,
) -> Vec<DataError> {
    let mut errors = Vec::new();
    if items.is_empty() {
        errors.push(DataError("装饰掉落表为空".into()));
    }
    for i in items {
        if i.count == 0 || i.weight == 0 {
            errors.push(DataError(format!("装饰掉落表无效条目 {}", i.key)));
        } else if !known(&i.key) {
            errors.push(DataError(format!("装饰掉落表未知物品 {}", i.key)));
        } else if !is_decor_or_dye(&i.key) {
            errors.push(DataError(format!("装饰掉落表含非装饰物品 {}", i.key)));
        }
    }
    errors
}

/// 强化件作用的低档掉落组。说明列只写“低档掉落组”，暂按最低一档（常见）处理，见分片 README。
pub const BOOSTED_LOW_GROUPS: [LootGroup; 1] = [LootGroup::Common];

/// 各掉落组的实际权重：强化后低档组权重减半（向下取整），其余不变。
pub fn group_weights(boosted: bool) -> [u32; 3] {
    LootGroup::ALL.map(|g| {
        if boosted && BOOSTED_LOW_GROUPS.contains(&g) {
            g.weight() / 2
        } else {
            g.weight()
        }
    })
}

/// 抽中的掉落组下标。保底到期（距保底还剩 1 次）时直接给稀有组，强化也不能绕开；
/// 否则按权重把 `0..10000` 的抽签值分档，未强化时与既有发放一致。
pub fn pick_group(boosted: bool, j_group: u32, pity_distance: u32) -> usize {
    if pity_distance == 1 {
        return LootGroup::Rare.index();
    }
    let weights = group_weights(boosted);
    let total: u64 = weights.iter().map(|w| u64::from(*w)).sum();
    let mut slot = u64::from(j_group.min(JUDGE_RANGE - 1)) * total / u64::from(JUDGE_RANGE);
    for (i, w) in weights.iter().enumerate() {
        if slot < u64::from(*w) {
            return i;
        }
        slot -= u64::from(*w);
    }
    LootGroup::Rare.index()
}

/// 强化失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoostError {
    /// 强化件只能与一级奖励袋合成。
    NotTierOne,
    /// 这个袋已经强化过，每个袋最多强化一次。
    AlreadyBoosted,
}

/// 已强化的奖励袋记录。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BoostLedger {
    boosted: BTreeSet<BagId>,
}

impl BoostLedger {
    /// 把强化件用在一个一级奖励袋上；失败不改变记录。
    pub fn boost(&mut self, bag: BagId) -> Result<(), BoostError> {
        if bag.tier != BOOST_BASE_TIER {
            return Err(BoostError::NotTierOne);
        }
        if !self.boosted.insert(bag) {
            return Err(BoostError::AlreadyBoosted);
        }
        Ok(())
    }

    /// 这个袋是否已强化。
    pub fn is_boosted(&self, bag: BagId) -> bool {
        self.boosted.contains(&bag)
    }
}

/// 预览里一个掉落组的信息。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupPreview {
    /// 掉落组。
    pub group: LootGroup,
    /// 实际权重（强化后已减半）。
    pub weight: u32,
    /// 组内单次掉落的最少数量。
    pub min_count: u32,
    /// 组内单次掉落的最多数量。
    pub max_count: u32,
}

/// 奖励袋预览：三个组与距保底的次数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BagPreview {
    /// 三个掉落组，顺序同 [`LootGroup::ALL`]。
    pub groups: Vec<GroupPreview>,
    /// 距保底稀有组还要开几次；1 表示下一个必出稀有。
    pub pity_distance: u32,
    /// 保底周期：每连续这么多个袋里必有一个稀有组。
    pub pity_cycle: u32,
}

/// 只读预览一张掉落表：显示权重、数量范围与保底。只借用账本，不推进随机序列。
pub fn preview(table: &BagTable, boosted: bool, issuer: &Issuer, player: u64) -> BagPreview {
    let weights = group_weights(boosted);
    let groups = LootGroup::ALL
        .into_iter()
        .map(|g| {
            let counts = table.groups[g.index()].iter().map(|i| i.count);
            GroupPreview {
                group: g,
                weight: weights[g.index()],
                min_count: counts.clone().min().unwrap_or(0),
                max_count: counts.max().unwrap_or(0),
            }
        })
        .collect();
    BagPreview {
        groups,
        pity_distance: issuer.progress(player, table.tier).0,
        pity_cycle: PITY_MISSES + 1,
    }
}
