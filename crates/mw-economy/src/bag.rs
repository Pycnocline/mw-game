use crate::{judge, rng::JUDGE_RANGE, DataError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const GROUP_WEIGHTS: [u32; 3] = [70, 25, 5];
pub const PITY_MISSES: u32 = 9;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BagItem {
    pub key: String,
    pub count: u32,
    pub weight: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BagTable {
    pub tier: u8,
    pub groups: [Vec<BagItem>; 3],
}

pub fn validate_table(
    t: &BagTable,
    known: &dyn Fn(&str) -> bool,
    mainline: &dyn Fn(&str) -> bool,
) -> Vec<DataError> {
    let mut errors = Vec::new();
    let mut fail = |s: String| errors.push(DataError(format!("奖励袋等级 {}，{s}", t.tier)));
    if !(1..=4).contains(&t.tier) {
        fail("超出范围".into());
    }
    for (group, items) in t.groups.iter().enumerate() {
        if items.is_empty() {
            fail(format!("第 {group} 组为空"));
        }
        for i in items {
            if i.count == 0 || i.weight == 0 || i.key.trim().is_empty() {
                fail(format!("无效条目 {}", i.key));
            } else if !known(&i.key) {
                fail(format!("未知物品 {}", i.key));
            } else if mainline(&i.key) {
                fail(format!("主线必需首件 {}", i.key));
            }
        }
    }
    errors
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BagId {
    pub player: u64,
    pub tier: u8,
    pub seq: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bag {
    pub id: BagId,
    pub items: Vec<(String, u32)>,
    pub rare: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub id: BagId,
    pub items: Vec<(String, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueError {
    UnknownTier,
    InvalidRoll,
    Exhausted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    Unknown,
    NoSpace,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Ledger")]
pub struct Issuer {
    seed: u64,
    tables: Vec<BagTable>,
    issued: BTreeMap<u64, Bag>,
    opened: BTreeSet<BagId>,
    // 按确定的发放顺序从发放记录恢复两张索引，无需重抽。
    #[serde(skip)]
    by_id: BTreeMap<BagId, u64>,
    #[serde(skip)]
    counters: BTreeMap<(u64, u8), (u32, u64)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
    seed: u64,
    tables: Vec<BagTable>,
    issued: BTreeMap<u64, Bag>,
    opened: BTreeSet<BagId>,
}

impl TryFrom<Ledger> for Issuer {
    type Error = DataError;
    fn try_from(ledger: Ledger) -> Result<Self, Self::Error> {
        let mut issuer = Self {
            seed: ledger.seed,
            tables: ledger.tables,
            issued: ledger.issued,
            opened: ledger.opened,
            by_id: BTreeMap::new(),
            counters: BTreeMap::new(),
        };
        issuer.restore()?;
        Ok(issuer)
    }
}

fn pick(items: &[BagItem], roll: u32) -> &BagItem {
    let total: u128 = items.iter().map(|i| u128::from(i.weight)).sum();
    let mut slot = u128::from(roll) * total / u128::from(JUDGE_RANGE);
    for item in items {
        if slot < u128::from(item.weight) {
            return item;
        }
        slot -= u128::from(item.weight);
    }
    unreachable!("表非空、权重为正且抽签值小于 10000")
}

impl Issuer {
    /// 直接传入表时，调用方用 validate_table 核对注册表与主线。
    pub fn new(seed: u64, tables: Vec<BagTable>) -> Result<Self, DataError> {
        Self::try_from(Ledger {
            seed,
            tables,
            issued: BTreeMap::new(),
            opened: BTreeSet::new(),
        })
    }
    pub fn from_json(
        seed: u64,
        text: &str,
        known: &dyn Fn(&str) -> bool,
        mainline: &dyn Fn(&str) -> bool,
    ) -> Result<Self, DataError> {
        let tables = serde_json::from_str::<Vec<BagTable>>(text)?;
        for table in &tables {
            if let Some(e) = validate_table(table, known, mainline).into_iter().next() {
                return Err(e);
            }
        }
        Self::new(seed, tables)
    }

    /// 某一级的掉落表；没有该级返回 `None`。
    pub fn table(&self, tier: u8) -> Option<&BagTable> {
        self.tables.iter().find(|t| t.tier == tier)
    }

    pub fn progress(&self, player: u64, tier: u8) -> (u32, u64) {
        let (misses, seq) = self
            .counters
            .get(&(player, tier))
            .copied()
            .unwrap_or_default();
        (PITY_MISSES + 1 - misses, seq)
    }

    pub fn issue(&mut self, event: u64, player: u64, tier: u8) -> Result<Bag, IssueError> {
        let seq = self.progress(player, tier).1;
        let roll = |tag| judge(self.seed, &[player, u64::from(tier), seq, tag]);
        self.issue_with(event, player, tier, roll(1), roll(2))
    }

    pub fn issue_with(
        &mut self,
        event: u64,
        player: u64,
        tier: u8,
        j_group: u32,
        j_item: u32,
    ) -> Result<Bag, IssueError> {
        if let Some(b) = self.issued.get(&event) {
            return Ok(b.clone());
        }
        let table = self
            .tables
            .iter()
            .find(|t| t.tier == tier)
            .ok_or(IssueError::UnknownTier)?;
        if j_group >= JUDGE_RANGE || j_item >= JUDGE_RANGE {
            return Err(IssueError::InvalidRoll);
        }
        let (distance, seq) = self.progress(player, tier);
        let group = if distance == 1 || j_group / 100 >= GROUP_WEIGHTS[0] + GROUP_WEIGHTS[1] {
            2
        } else if j_group / 100 >= GROUP_WEIGHTS[0] {
            1
        } else {
            0
        };
        let item = pick(&table.groups[group], j_item);
        let id = BagId { player, tier, seq };
        let b = Bag {
            id,
            items: vec![(item.key.clone(), item.count)],
            rare: group == 2,
        };
        self.record(id, b.rare).ok_or(IssueError::Exhausted)?;
        self.by_id.insert(id, event);
        self.issued.insert(event, b.clone());
        Ok(b)
    }

    pub fn open(&mut self, id: BagId, space_ok: bool) -> Result<Receipt, OpenError> {
        self.open_once(id, space_ok).map(|(receipt, _)| receipt)
    }

    /// 回执可重读。只有第二个返回值为 true 时调用方才应入库。
    pub fn open_once(&mut self, id: BagId, space_ok: bool) -> Result<(Receipt, bool), OpenError> {
        let event = self.by_id.get(&id).ok_or(OpenError::Unknown)?;
        if !space_ok && !self.opened.contains(&id) {
            return Err(OpenError::NoSpace);
        }
        let receipt = Receipt {
            id,
            items: self.issued[event].items.clone(),
        };
        Ok((receipt, self.opened.insert(id)))
    }

    fn record(&mut self, id: BagId, rare: bool) -> Option<()> {
        let (misses, seq) = self.counters.entry((id.player, id.tier)).or_default();
        if *seq != id.seq || (!rare && *misses >= PITY_MISSES) {
            return None;
        }
        *seq = seq.checked_add(1)?;
        *misses = if rare { 0 } else { *misses + 1 };
        Some(())
    }

    fn restore(&mut self) -> Result<(), DataError> {
        let mut tiers = BTreeSet::new();
        for t in &self.tables {
            if !tiers.insert(t.tier) {
                return Err(DataError(format!("重复奖励袋等级 {}", t.tier)));
            }
            if let Some(e) = validate_table(t, &|_| true, &|_| false).into_iter().next() {
                return Err(e);
            }
        }
        let invalid = || DataError("无效奖励袋账本".into());
        for (&event, b) in &self.issued {
            let t = self
                .tables
                .iter()
                .find(|t| t.tier == b.id.tier)
                .ok_or_else(invalid)?;
            let [(key, count)] = b.items.as_slice() else {
                return Err(invalid());
            };
            if !t.groups.iter().enumerate().any(|(g, items)| {
                (g == 2) == b.rare && items.iter().any(|i| i.key == *key && i.count == *count)
            }) || self.by_id.insert(b.id, event).is_some()
            {
                return Err(invalid());
            }
        }
        for id in self.by_id.keys().copied().collect::<Vec<_>>() {
            let rare = self.issued[&self.by_id[&id]].rare;
            self.record(id, rare).ok_or_else(invalid)?;
        }
        if self.opened.iter().any(|id| !self.by_id.contains_key(id)) {
            return Err(invalid());
        }
        Ok(())
    }
}
