//! 服务端战斗宿主：规则全在共享的 `mw_mod_combat::host`（与单机同一份），这里只做接线。
//!
//! - 状态：[`CombatServer`] 持有 [`CombatHost`]，独占 `combat_state` 域，与单机同名同字节。
//! - 生物：敌怪是生物台账里的 `base:mob_wanderer` 个体，经现有生物通道发布，在线客户端不需要新协议。
//! - 推进：模拟线程每刻调 [`step`]，按世界毫秒时钟刷怪、追击，并记下对玩家的命中。
//! - 攻击：新增的 `Attack` 命令经 [`attack`] 核对触达，用手持物伤害结算，击倒后移除生物并给骨头。
//! - 玩家伤害：本模块不改体征，只把命中放进 [`CombatServer::take_hits`] 的队列，由玩家体征接线消费。
//! - 与单机不同：击倒的骨头直接入包（与服务端其他方块掉落一致），放不下就丢；
//!   光照按“头顶有无遮挡”和附近发光方块估算，没有单机的逐格传播；多名玩家时，
//!   刷怪对象按序号轮流，追击取最近的玩家。

pub(in crate::authority) mod attack;
mod ground;
mod step;
#[cfg(test)]
mod tests;

use crate::authority::wildlife::Wildlife;
use anyhow::{anyhow, Result};
use mw_items::ItemRegistry;
use mw_mod_combat::host::{
    ActorInfo, ActorLookup, CombatHost, BONE_ITEM, COMBAT_ITEMS_JSON, COMBAT_RECIPES_JSON,
    COMBAT_STATE_DOMAIN, IRON_SWORD, MOB_KINDS, MOB_SPEC, WOODEN_SWORD,
};
use mw_runtime::{ActorSpec, PackPlan, StateStore};
use mw_session::PlayerId;
use mw_world::environment::WeatherRegistry;
use std::collections::{BTreeSet, VecDeque};

pub(in crate::authority) use step::MobHit;

/// 清单里的战斗包标识，对应 `mw_pack_host::COMBAT_MANIFEST`。
const COMBAT_PACK: &str = mw_pack_host::COMBAT_MANIFEST.id;
/// 待消费的命中队列上限，超出时丢最旧的。
const MAX_PENDING_HITS: usize = 256;

/// 战斗宿主与它需要的时间读数。
pub(in crate::authority) struct CombatServer {
    host: CombatHost,
    last_ms: u64,
    hits: VecDeque<MobHit>,
    flags: Vec<ground::Flags>,
    weather: WeatherRegistry,
    /// 创造模式玩家：敌怪不索敌、不追击，但仍可在其附近刷怪。
    passive: BTreeSet<PlayerId>,
}

/// 计划里有战斗时，生物台账要登记的敌怪种类。
pub(in crate::authority) fn kinds(plan: &PackPlan) -> Vec<(&'static str, ActorSpec)> {
    if plan.contains(COMBAT_PACK) {
        MOB_KINDS.iter().map(|&k| (k, MOB_SPEC)).collect()
    } else {
        Vec::new()
    }
}

/// 计划里有战斗时把战斗物品追加到目录末尾（在基础沙盒与其他包之后），返回是否追加。
pub(in crate::authority) fn append_items(
    plan: &PackPlan,
    catalog: &mut mw_items::Catalog,
) -> Result<bool> {
    if !plan.contains(COMBAT_PACK) {
        return Ok(false);
    }
    catalog
        .append(COMBAT_ITEMS_JSON, COMBAT_RECIPES_JSON)
        .map_err(|e| anyhow!("combat items {e:?}"))?;
    Ok(true)
}

/// 生物台账读数，导入旧布局用。
struct Book<'a>(&'a Wildlife);

impl ActorLookup for Book<'_> {
    fn actor(&self, id: u64) -> Option<ActorInfo> {
        let rec = self.0.actor_record(id)?;
        Some(ActorInfo {
            is_mob: MOB_KINDS.iter().any(|k| self.0.is_kind(id, k)),
            pos_mm: rec.pose.pos_mm,
        })
    }
}

/// 装配战斗宿主。计划里没有战斗、或物品表缺战斗物品时不接线，`combat_state` 域原样保留。
/// 读不出的壳层拒绝开服；当前布局内部读不出则从空起步并记日志，与单机一致。
pub(in crate::authority) fn open(
    plan: &PackPlan,
    store: &mut dyn StateStore,
    (seed, now): (i64, u64),
    wildlife: &Wildlife,
    (items, block_names): (&ItemRegistry, &[String]),
) -> Result<Option<CombatServer>> {
    if !plan.contains(COMBAT_PACK) {
        return Ok(None);
    }
    if [BONE_ITEM, WOODEN_SWORD, IRON_SWORD]
        .iter()
        .any(|key| items.id(key).is_none())
    {
        eprintln!("mw-network: 物品表缺少战斗物品，战斗玩法包本次不接线");
        return Ok(None);
    }
    let bytes = store.read_state(COMBAT_STATE_DOMAIN)?;
    let (host, note) = CombatHost::open(seed as u64, now, bytes.as_deref(), &Book(wildlife))
        .map_err(|e| anyhow!("{COMBAT_STATE_DOMAIN}: {e}"))?;
    if let Some(note) = note {
        eprintln!("{note}, starting empty");
    }
    Ok(Some(CombatServer {
        host,
        last_ms: now,
        hits: VecDeque::new(),
        flags: ground::flag_table(block_names)?,
        weather: WeatherRegistry::new(),
        passive: BTreeSet::new(),
    }))
}

impl CombatServer {
    /// 不带生物台账的空战斗宿主，只给体征接线的测试注入命中用。
    #[cfg(test)]
    pub(in crate::authority) fn bare() -> Self {
        Self {
            host: CombatHost::new(1),
            last_ms: 0,
            hits: VecDeque::new(),
            flags: Vec::new(),
            weather: WeatherRegistry::new(),
            passive: BTreeSet::new(),
        }
    }

    /// 写 `combat_state` 域，字节与单机相同。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(COMBAT_STATE_DOMAIN, &self.host.save())?;
        Ok(())
    }

    /// 取走自上次以来敌怪对玩家的命中，按发生顺序。玩家体征接线消费它并扣血。
    pub(in crate::authority) fn take_hits(&mut self) -> Vec<MobHit> {
        self.hits.drain(..).collect()
    }

    pub(in crate::authority) fn push_hit(&mut self, hit: MobHit) {
        if self.hits.len() == MAX_PENDING_HITS {
            self.hits.pop_front();
        }
        self.hits.push_back(hit);
    }
}
