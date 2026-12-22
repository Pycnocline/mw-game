//! 每位村民的当日成交记录与报价。

use crate::{OfferBook, Side};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 一笔算好但还没落账的交易。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    /// 条目名。
    pub offer: String,
    /// 方向。
    pub side: Side,
    /// 物品名。
    pub item: String,
    /// 过手的总件数。
    pub items: u32,
    /// 总工分：卖货时是玩家收入，买货时是玩家支出。
    pub coins: u64,
    lots: u32,
    day: u64,
}

/// 交易被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeError {
    /// 没有这条交易，或数量为零。
    Unknown,
    /// 还没到开放的时代。
    Locked,
    /// 工分不够。
    Poor {
        /// 这一笔要多少工分。
        need: u64,
    },
    /// 今天剩下的手数不够。
    SoldOut {
        /// 今天还能成交的手数。
        left: u32,
    },
}

/// 一位村民今天的成交记录。换了游戏日就清零，即补货。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    day: u64,
    traded: BTreeMap<String, u32>,
}

/// 第 `lot` 手（从 0 数）的收购价：卖得越多越低，最低为原价一半（向上取整）。
fn sell_price(base: u32, lot: u32, limit: u32) -> u64 {
    let spread = u64::from(base / 2);
    let drop = spread * u64::from(lot) / u64::from(limit.saturating_sub(1).max(1));
    u64::from(base) - drop.min(spread)
}

impl Ledger {
    /// 某条目在 `day` 这天已经成交的手数。
    pub fn traded(&self, offer: &str, day: u64) -> u32 {
        if self.day == day {
            self.traded.get(offer).copied().unwrap_or(0)
        } else {
            0
        }
    }

    /// 报价。不改任何状态；工分和背包够不够由宿主核对。
    pub fn quote(
        &self,
        book: &OfferBook,
        offer: &str,
        lots: u32,
        era: u8,
        day: u64,
    ) -> Result<Quote, TradeError> {
        let found = book.get(offer).filter(|_| lots > 0);
        let found = found.ok_or(TradeError::Unknown)?;
        if !found.gate.open(era) {
            return Err(TradeError::Locked);
        }
        let done = self.traded(offer, day);
        let left = found.daily_limit.saturating_sub(done);
        if lots > left {
            return Err(TradeError::SoldOut { left });
        }
        let coins = match found.side {
            Side::Buy => u64::from(found.price) * u64::from(lots),
            Side::Sell => (done..done + lots)
                .map(|lot| sell_price(found.price, lot, found.daily_limit))
                .sum(),
        };
        Ok(Quote {
            offer: found.id.clone(),
            side: found.side,
            item: found.item.clone(),
            items: found.count.saturating_mul(lots),
            coins,
            lots,
            day,
        })
    }

    /// 落账。宿主只在收付都完成后调用一次。
    pub fn commit(&mut self, quote: &Quote) {
        if self.day != quote.day {
            self.day = quote.day;
            self.traded.clear();
        }
        *self.traded.entry(quote.offer.clone()).or_insert(0) += quote.lots;
    }
}

#[cfg(test)]
mod tests;
