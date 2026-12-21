//! 周期限购：上限随在线队友缩放、剩余次数、重置倒计时与余额视图。

use crate::{Account, Exchange, ExchangeEntry};

/// 队友缩放后的每日上限：基础上限乘以在线人数（至少按 1 人计），结果饱和不溢出。
pub fn scaled_limit(base: u32, online: u32) -> u32 {
    base.saturating_mul(online.max(1))
}

/// 按在线队友数缩放每个条目的每日上限，得到可用于结算的兑换表；
/// 缩放后单次可得数量会溢出的条目保持基础上限。
pub fn scaled_exchange(ex: &Exchange, online: u32) -> Exchange {
    let entries = ex
        .entries
        .iter()
        .map(|e| {
            let limit = scaled_limit(e.daily_limit, online);
            let ok = e.give.1.checked_mul(limit).is_some();
            ExchangeEntry {
                daily_limit: if ok { limit } else { e.daily_limit },
                ..e.clone()
            }
        })
        .collect();
    Exchange { entries }
}

/// 一个条目当天的限购显示。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitView {
    /// 缩放后的上限。
    pub limit: u32,
    /// 今日已兑换次数。
    pub used: u32,
    /// 剩余次数。
    pub remaining: u32,
}

/// 条目在 `day` 当天的限购显示（上限随在线队友数缩放）。
pub fn limit_view(entry: &ExchangeEntry, acc: &Account, online: u32, day: u32) -> LimitView {
    let scaled = scaled_exchange(
        &Exchange {
            entries: vec![entry.clone()],
        },
        online,
    );
    let limit = scaled.entries[0].daily_limit;
    let used = acc.bought(&entry.id, day);
    LimitView {
        limit,
        used,
        remaining: limit.saturating_sub(used),
    }
}

/// 距离下一个游戏日重置还有多少毫秒；`day_ms` 为一个游戏日的毫秒数，为 0 时返回 0。
pub fn reset_in_ms(now_ms: u64, day_ms: u64) -> u64 {
    if day_ms == 0 {
        return 0;
    }
    day_ms - now_ms % day_ms
}

/// 背包界面与兑换机显示的余额视图（不是物品）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalanceView {
    /// 当前余额。
    pub coins: u64,
    /// 今日已兑换的总次数。
    pub used_today: u32,
    /// 今日总额度（按在线队友缩放后各条目上限之和）。
    pub quota_today: u32,
}

/// 汇总余额与今日已兑换额度，只统计当前阶段可买的条目。
pub fn balance_view(
    ex: &Exchange,
    acc: &Account,
    wallet_coins: u64,
    player_stage: u8,
    online: u32,
    day: u32,
) -> BalanceView {
    let (mut used, mut quota) = (0u32, 0u32);
    for (entry, vis) in ex.listing(player_stage) {
        if vis == crate::Visibility::Buyable {
            let v = limit_view(entry, acc, online, day);
            used = used.saturating_add(v.used);
            quota = quota.saturating_add(v.limit);
        }
    }
    BalanceView {
        coins: wallet_coins,
        used_today: used,
        quota_today: quota,
    }
}
