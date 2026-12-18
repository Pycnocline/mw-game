use crate::DataError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const REWARD_NORMAL: u32 = 1;
pub const REWARD_STAR: u32 = 5;

pub fn coin_reward(star: bool) -> u32 {
    if star {
        REWARD_STAR
    } else {
        REWARD_NORMAL
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum EntryKind {
    Convenience { unlock_stage: u8 },
    Material { stage: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeEntry {
    pub id: String,
    pub kind: EntryKind,
    pub price: u32,
    pub daily_limit: u32,
    pub give: (String, u32),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub coins: u64,
    day: u32,
    bought: BTreeMap<String, u32>,
}

impl Account {
    pub fn new(coins: u64) -> Self {
        Self {
            coins,
            ..Self::default()
        }
    }
    pub fn bought(&self, id: &str, day: u32) -> u32 {
        if day == self.day {
            self.bought.get(id).copied().unwrap_or(0)
        } else {
            0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Buyable,
    NextStage,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuyError {
    Unknown,
    NotUnlocked,
    NotEnough { need: u64, have: u64 },
    LimitReached { limit: u32 },
}

#[derive(Clone, Debug)]
pub struct Exchange {
    pub entries: Vec<ExchangeEntry>,
}

impl EntryKind {
    fn visibility(self, player_stage: u8) -> Option<Visibility> {
        let next = player_stage.checked_add(1);
        match self {
            Self::Material { stage } if stage.checked_add(1) == Some(player_stage) => {
                Some(Visibility::Buyable)
            }
            Self::Material { stage } if stage == player_stage && next.is_some() => {
                Some(Visibility::NextStage)
            }
            Self::Convenience { unlock_stage } if unlock_stage <= player_stage => {
                Some(Visibility::Buyable)
            }
            Self::Convenience { unlock_stage } if next == Some(unlock_stage) => {
                Some(Visibility::NextStage)
            }
            _ => None,
        }
    }
}

impl Exchange {
    pub fn listing(&self, player_stage: u8) -> Vec<(&ExchangeEntry, Visibility)> {
        self.entries
            .iter()
            .filter_map(|entry| Some((entry, entry.kind.visibility(player_stage)?)))
            .collect()
    }

    /// 传入单调的游戏日。余额、限购和交付数量都通过检查后才结算。
    pub fn buy(
        &self,
        acc: &mut Account,
        id: &str,
        times: u32,
        player_stage: u8,
        day: u32,
    ) -> Result<(String, u32), BuyError> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.id == id)
            .ok_or(BuyError::Unknown)?;
        if entry.kind.visibility(player_stage) != Some(Visibility::Buyable) || day < acc.day {
            return Err(BuyError::NotUnlocked);
        }
        let limit = entry.daily_limit;
        let bought = acc.bought(id, day);
        if times > limit.saturating_sub(bought) {
            return Err(BuyError::LimitReached { limit });
        }
        let count = entry
            .give
            .1
            .checked_mul(times)
            .ok_or(BuyError::LimitReached { limit })?;
        let need = u64::from(times) * u64::from(entry.price);
        if need > acc.coins {
            return Err(BuyError::NotEnough {
                need,
                have: acc.coins,
            });
        }
        if times != 0 {
            if day > acc.day {
                acc.bought.clear();
                acc.day = day;
            }
            acc.coins -= need;
            acc.bought.insert(id.into(), bought + times);
        }
        Ok((entry.give.0.clone(), count))
    }

    /// 明确标为 pending 的样例保留在内容文件里，定价前不进入可见列表。
    pub fn from_json(text: &str) -> Result<Exchange, DataError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Data {
            entries: Vec<Row>,
        }
        #[derive(Deserialize)]
        #[serde(untagged, deny_unknown_fields)]
        enum Row {
            Ready(ExchangeEntry),
            Pending {
                id: String,
                #[serde(rename = "kind")]
                _kind: EntryKind,
                pending: String,
            },
        }
        let mut entries = Vec::new();
        let mut ids = BTreeSet::new();
        for row in serde_json::from_str::<Data>(text)?.entries {
            let id = match &row {
                Row::Ready(entry) => &entry.id,
                Row::Pending { id, .. } => id,
            };
            if id.trim().is_empty() || !ids.insert(id.clone()) {
                return Err(DataError(format!("重复或空兑换条目 {id}")));
            }
            match row {
                Row::Ready(e) => {
                    if e.price == 0
                        || e.daily_limit == 0
                        || e.give.0.trim().is_empty()
                        || e.give.1 == 0
                        || e.give.1.checked_mul(e.daily_limit).is_none()
                    {
                        return Err(DataError(format!("无效兑换条目 {}", e.id)));
                    }
                    entries.push(e);
                }
                Row::Pending { ref pending, .. } if pending.trim().is_empty() => {
                    return Err(DataError(format!("缺少待确认内容 {id}")))
                }
                Row::Pending { .. } => {}
            }
        }
        Ok(Self { entries })
    }
}
