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
mod blasted;
mod ground;
pub(in crate::authority) mod hound;
mod sites;
mod step;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_despawn;
#[cfg(test)]
mod tests_knockback;

use crate::authority::wildlife::Wildlife;
use anyhow::{anyhow, Result};
use mw_items::ItemRegistry;
use mw_mod_combat::host::HOUND_MIN_STAGE;
use mw_mod_combat::host::{
    ActorInfo, ActorLookup, Calm, CombatHost, BONE_ITEM, COMBAT_STATE_DOMAIN, IRON_SWORD,
    MOB_KINDS, WOODEN_SWORD,
};
use mw_runtime::{PackPlan, StateStore};
use mw_sandbox::opening::{CALM_ARCHER_PERCENT, CALM_MS, REVIVE_SHELTER_MS};
use mw_session::PlayerId;
use mw_world::environment::WeatherRegistry;
use std::collections::{BTreeSet, VecDeque};

pub(in crate::authority) use step::MobHit;

/// 清单里的战斗包标识，对应 `mw_mod_combat::MANIFEST`。
const COMBAT_PACK: &str = mw_mod_combat::MANIFEST.id;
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
    /// 地面设施的扫描状态与待落地的路障损毁。
    sites: sites::SiteScan,
    /// 工作犬的主人。
    owners: hound::Owners,
    /// 待单独告诉某名玩家的话。
    told: Vec<(PlayerId, String)>,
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
    let mut host = host;
    // 服务端还没有进度系统给阶段，工作犬从一开始就会出现（与单机一致）。
    host.set_stage(HOUND_MIN_STAGE);
    host.set_calm(Calm {
        until_ms: CALM_MS,
        archer_percent: CALM_ARCHER_PERCENT,
    });
    Ok(Some(CombatServer {
        owners: hound::load(store)?,
        told: Vec::new(),
        host,
        last_ms: now,
        hits: VecDeque::new(),
        flags: ground::flag_table(block_names)?,
        weather: WeatherRegistry::new(),
        passive: BTreeSet::new(),
        sites: sites::SiteScan::new(block_names),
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
            sites: sites::SiteScan::new(&[]),
            owners: Default::default(),
            told: Vec::new(),
        }
    }

    /// 玩家死后复活：一段时间内敌怪不盯他。
    pub(in crate::authority) fn player_revived(&mut self, now: u64, player: PlayerId) {
        self.host.player_revived(now, player.0, REVIVE_SHELTER_MS);
    }

    /// 写 `combat_state` 域，字节与单机相同。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(COMBAT_STATE_DOMAIN, &self.host.save())?;
        hound::save(&self.owners, store)?;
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
