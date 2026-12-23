//! 确定性伪随机（SplitMix64）与铭刻台三路线预览生成。

use crate::catalog::{find_enchant, CATALOG};
use crate::ops::{cost_inscribe, validate_state};
use crate::resonance::ResonanceSummary;
use crate::types::{EnchantData, EnchantEntry, Lineage, TargetKind};

/// 确定性 FNV-1a 64 位哈希，用于把稳定标识或坐标混入种子。
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// SplitMix64 纯整数确定性伪随机生成器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// 使用给定 64 位种子初始化生成器。
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// 产出下一个 64 位伪随机数。
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 产出 `0..upper` 内的整数（固定 64 位取模以保证 32/64 位平台一致）；`upper == 0` 时返回 `0`。
    pub fn next_bound(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        (self.next_u64() % (upper as u64)) as usize
    }
}

/// 铭刻候选池派生输入（全部由稳定整数构成）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewSeed {
    /// 世界种子。
    pub world_seed: u64,
    /// 玩家稳定标识哈希。
    pub player_id_hash: u64,
    /// 玩家当前的 `ench_nonce`。
    pub ench_nonce: u64,
    /// 铭刻台坐标哈希。
    pub table_pos_hash: u64,
    /// 共鸣阵扫描结果哈希。
    pub resonance_hash: u64,
}

impl PreviewSeed {
    /// 合并为单个 64 位确定性种子。
    pub fn combined(&self) -> u64 {
        let mut rng = SplitMix64::new(self.world_seed);
        let mut acc = rng.next_u64();
        for part in [
            self.player_id_hash,
            self.ench_nonce,
            self.table_pos_hash,
            self.resonance_hash,
        ] {
            acc = SplitMix64::new(acc ^ part).next_u64();
        }
        acc
    }
}

/// 铭刻台的三条候选路线。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteKind {
    /// 稳健铭刻：倾向典籍与主谱系，保证无禁忌刻痕。
    Steady,
    /// 专精铭刻：严格按权重最高的前二谱系生成，无禁忌刻痕。
    Specialized,
    /// 禁忌冒险：仅在深渊权重 `>= 150‰` 或 3 阶阵解锁，附带 1 条可选禁忌刻痕。
    Forbidden,
}

/// 单条候选路线的预览结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteOffer {
    /// 路线类型。
    pub kind: RouteKind,
    /// 规范升序排列的候选词条列表。
    pub entries: Vec<EnchantEntry>,
    /// 所需历练点数。
    pub xp_cost: u64,
    /// 所需主谱系触媒对应的谱系。
    pub catalyst_lineage: Lineage,
    /// 所需主谱系触媒数量（等于阶位）。
    pub catalyst_count: u32,
}

/// 按权重降序（并列按 [`Lineage::ALL`] 顺序）返回排名前二的谱系。
fn top_two_lineages(weights: [u32; 6]) -> (Lineage, Lineage) {
    let mut order = Lineage::ALL;
    order.sort_by(|a, b| {
        weights[b.index()]
            .cmp(&weights[a.index()])
            .then_with(|| a.index().cmp(&b.index()))
    });
    (order[0], order[1])
}

fn can_append(target: TargetKind, existing: &[EnchantEntry], id: &str, level: u8) -> bool {
    let mut trial = EnchantData {
        entries: existing.to_vec(),
        ..EnchantData::default()
    };
    if trial.contains(id) {
        return false;
    }
    trial.entries.push(EnchantEntry::new(id, level));
    trial.sort_entries();
    validate_state(target, &trial).is_ok()
}

fn regular_pool(target: TargetKind, lineages: &[Lineage]) -> Vec<&'static str> {
    let strict: Vec<&'static str> = CATALOG
        .iter()
        .filter(|d| !d.is_curse && d.targets.allows(target) && lineages.contains(&d.lineage))
        .map(|d| d.id)
        .collect();
    if !strict.is_empty() {
        return strict;
    }
    CATALOG
        .iter()
        .filter(|d| !d.is_curse && d.targets.allows(target))
        .map(|d| d.id)
        .collect()
}

fn pick_level(rng: &mut SplitMix64, id: &str, tier: u8, bonus: u8) -> u8 {
    let max_lv = find_enchant(id).map_or(1, |d| d.max_level);
    let cap = tier.saturating_add(bonus).min(max_lv).max(1);
    if bonus > 0 || cap == 1 {
        return cap;
    }
    let roll = rng.next_bound(100);
    if roll < 55 {
        cap
    } else {
        cap.saturating_sub(1).max(1)
    }
}

fn try_add_second(
    rng: &mut SplitMix64,
    target: TargetKind,
    pool: &[&'static str],
    entries: &mut Vec<EnchantEntry>,
    tier: u8,
) {
    let candidates: Vec<&'static str> = pool
        .iter()
        .copied()
        .filter(|id| can_append(target, entries, id, 1))
        .collect();
    if candidates.is_empty() {
        return;
    }
    let id = candidates[rng.next_bound(candidates.len())];
    let lv = pick_level(rng, id, tier, 0);
    if can_append(target, entries, id, lv) {
        entries.push(EnchantEntry::new(id, lv));
    }
}

/// 生成铭刻台当前状态下的 2 或 3 条确定性候选路线。
pub fn generate_preview(
    seed: &PreviewSeed,
    resonance: &ResonanceSummary,
    target: TargetKind,
) -> Vec<RouteOffer> {
    let mut rng = SplitMix64::new(seed.combined());
    let (primary, secondary) = top_two_lineages(resonance.weights_permille);
    let (xp_cost, catalyst_count) = cost_inscribe(resonance.tier);
    let mut offers = Vec::with_capacity(3);

    // 1. 稳健铭刻：倾向典籍与当前主谱系，保证无禁忌刻痕。
    let steady_pool = regular_pool(target, &[Lineage::Archive, primary]);
    if !steady_pool.is_empty() {
        let id = steady_pool[rng.next_bound(steady_pool.len())];
        let lv = pick_level(&mut rng, id, resonance.tier, 0);
        offers.push(RouteOffer {
            kind: RouteKind::Steady,
            entries: vec![EnchantEntry::new(id, lv)],
            xp_cost,
            catalyst_lineage: primary,
            catalyst_count,
        });
    }

    // 2. 专精铭刻：严格按权重最高的前二谱系生成；3 阶可出双词条。
    let spec_pool = regular_pool(target, &[primary, secondary]);
    if !spec_pool.is_empty() {
        let first = spec_pool[rng.next_bound(spec_pool.len())];
        let lv = pick_level(&mut rng, first, resonance.tier, 0);
        let mut entries = vec![EnchantEntry::new(first, lv)];
        if resonance.tier >= 3 {
            try_add_second(&mut rng, target, &spec_pool, &mut entries, resonance.tier);
        }
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        offers.push(RouteOffer {
            kind: RouteKind::Specialized,
            entries,
            xp_cost,
            catalyst_lineage: primary,
            catalyst_count,
        });
    }

    // 3. 禁忌冒险：仅当深渊权重 >= 150‰ 或 3 阶阵时解锁。
    if resonance.forbidden_unlocked {
        let curses: Vec<&'static str> = CATALOG
            .iter()
            .filter(|d| d.is_curse && d.targets.allows(target))
            .map(|d| d.id)
            .collect();
        let all_reg = regular_pool(target, &Lineage::ALL);
        if !curses.is_empty() && !all_reg.is_empty() {
            let curse_id = curses[rng.next_bound(curses.len())];
            let mut entries = vec![EnchantEntry::new(curse_id, 1)];
            let reg_id = all_reg[rng.next_bound(all_reg.len())];
            let lv = pick_level(&mut rng, reg_id, resonance.tier, 1);
            if can_append(target, &entries, reg_id, lv) {
                entries.push(EnchantEntry::new(reg_id, lv));
            }
            if curse_id == "curse_unstable" || resonance.tier >= 3 {
                try_add_second(&mut rng, target, &all_reg, &mut entries, resonance.tier);
            }
            entries.sort_by(|a, b| a.id.cmp(&b.id));
            offers.push(RouteOffer {
                kind: RouteKind::Forbidden,
                entries,
                xp_cost,
                catalyst_lineage: Lineage::Abyssal,
                catalyst_count,
            });
        }
    }

    offers
}
