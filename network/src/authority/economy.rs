//! 服务端经济宿主：账本规则全在共享的 `mw_mod_economy::host`（与单机同一份），这里只做接线。
//!
//! - 状态：[`EconomyServer`] 持有 [`EconomyHost`]，独占 `economy_state` 域，与单机同名同字节。
//! - 精英奖励袋：战斗接线击倒精英时调 [`EconomyServer::elite_bag`]，在账本副本上签发并开袋，
//!   只返回背包放得下、物品表认识的物品；提交成功后才换入副本，放不下时账本不动。
//! - 与单机不同：袋内物品直接入包（与服务端骨头的做法一致），放不下就丢。

use anyhow::{anyhow, Result};
use mw_mod_economy::host::{EconomyHost, ECONOMY_STATE_DOMAIN};
use mw_mod_player::Op;
use mw_runtime::action::ResKey;
use mw_runtime::{PackPlan, StateStore};

/// 清单里的经济包标识，对应 `mw_mod_economy::MANIFEST`。
const ECONOMY_PACK: &str = mw_mod_economy::MANIFEST.id;

/// 经济宿主与它独占的账本。
#[cfg_attr(not(feature = "combat"), allow(dead_code))]
pub(in crate::authority) struct EconomyServer {
    pub(in crate::authority) host: EconomyHost,
}

/// 装配经济宿主。计划里没有经济包时不接线，`economy_state` 域原样保留。
/// 存档读不出时拒绝开服，与其他玩法包一致。
pub(in crate::authority) fn open(
    plan: &PackPlan,
    store: &mut dyn StateStore,
    seed: i64,
) -> Result<Option<EconomyServer>> {
    if !plan.contains(ECONOMY_PACK) {
        return Ok(None);
    }
    let bytes = store.read_state(ECONOMY_STATE_DOMAIN)?;
    let host = EconomyHost::open(seed as u64, bytes.as_deref())
        .map_err(|e| anyhow!("{ECONOMY_STATE_DOMAIN}: {e}"))?;
    Ok(Some(EconomyServer { host }))
}

impl EconomyServer {
    /// 精英倒下：在账本副本上签发并开袋，返回副本与能入包的 `Give`。
    /// `accepts` 判断一条 `Give` 背包放得下、物品表认识；不认识的键（袋内目前有三件还没有物品条目）
    /// 单独丢掉，不拖累其余。账本出错时返回原样副本与空列表。副本由调用方在提交成功后换入。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(in crate::authority) fn elite_bag(
        &self,
        now_ms: u64,
        who: (u64, u64),
        shape: (u32, u32),
        accepts: impl Fn(&Op) -> bool,
    ) -> (EconomyHost, Vec<Op>) {
        let mut ledger = self.host.clone();
        let items = ledger.elite_kill(now_ms, who, shape).unwrap_or_default();
        let gives = items
            .into_iter()
            .map(|(key, count)| Op::Give {
                key: ResKey::plain(key),
                count,
            })
            .filter(|op| accepts(op))
            .collect();
        (ledger, gives)
    }

    /// 写 `economy_state` 域，字节与单机相同。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(ECONOMY_STATE_DOMAIN, &self.host.save())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
