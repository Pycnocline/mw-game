//! 一个世界里的村民、他们的落脚点和成交账，以及玩家的工分。

use crate::{Ledger, OfferBook, Profession, Quote, Resident, Side, TradeError};
use mw_coord::Coord;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 本包的存档域。
pub const DOMAIN: &str = "village";

/// 原创的村民名字，按入住次序轮着取。
const NAMES: [&str; 10] = [
    "阿禾", "石墩", "铁栓", "小满", "阿穗", "青瓦", "老榆", "杏花", "大川", "麦冬",
];

/// 一位住下的村民。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    /// 身份。
    pub resident: Resident,
    /// 落脚点的方块坐标，村民不会走远。
    pub home: [Coord; 3],
    /// 当日成交。
    pub ledger: Ledger,
}

/// 村庄状态。村民按宿主给的生物编号存。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VillageState {
    /// 玩家手上的工分。
    pub coins: u64,
    /// 累计入住过几位，决定下一位的行当和名字。
    arrived: u64,
    members: BTreeMap<u64, Member>,
    /// 已经住进过村民的小村（按生成单元记）。
    #[serde(default)]
    founded: BTreeSet<[i64; 2]>,
}

impl VillageState {
    /// 什么都没有时不必写存档。
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// 安顿一位新村民，行当和名字按次序轮换。
    pub fn settle(&mut self, id: u64, home: [Coord; 3]) {
        let n = self.arrived as usize;
        self.arrived += 1;
        let resident = Resident {
            id,
            name: NAMES[n % NAMES.len()].to_owned(),
            profession: Profession::ALL[n % Profession::ALL.len()],
            post: None,
        };
        let ledger = Ledger::default();
        self.members.insert(
            id,
            Member {
                resident,
                home,
                ledger,
            },
        );
    }

    /// 这座小村还没住过人时记下来并返回真；每座只住一次。
    pub fn found(&mut self, cell: [i64; 2]) -> bool {
        self.founded.insert(cell)
    }

    /// 这座小村住过人没有。
    pub fn is_founded(&self, cell: [i64; 2]) -> bool {
        self.founded.contains(&cell)
    }

    /// 村民离开。
    pub fn leave(&mut self, id: u64) {
        self.members.remove(&id);
    }

    /// 按编号取村民。
    pub fn member(&self, id: u64) -> Option<&Member> {
        self.members.get(&id)
    }

    /// 向一位村民询价。只做他本行的买卖，买货还要工分够。
    pub fn quote(
        &self,
        book: &OfferBook,
        id: u64,
        offer: &str,
        era: u8,
        day: u64,
    ) -> Result<Quote, TradeError> {
        let member = self.member(id).ok_or(TradeError::Unknown)?;
        let theirs = book
            .get(offer)
            .is_some_and(|o| o.profession == member.resident.profession);
        if !theirs {
            return Err(TradeError::Unknown);
        }
        let quote = member.ledger.quote(book, offer, 1, era, day)?;
        if quote.side == Side::Buy && quote.coins > self.coins {
            return Err(TradeError::Poor { need: quote.coins });
        }
        Ok(quote)
    }

    /// 落账：记成交并收付工分。宿主先把物品收付清楚。
    pub fn commit(&mut self, id: u64, quote: &Quote) {
        let Some(member) = self.members.get_mut(&id) else {
            return;
        };
        member.ledger.commit(quote);
        self.coins = match quote.side {
            Side::Sell => self.coins.saturating_add(quote.coins),
            Side::Buy => self.coins.saturating_sub(quote.coins),
        };
    }

    /// 写成存档字节。
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("只含字符串键与整数")
    }

    /// 从存档字节读回。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests;
