//! 额外维度的模拟实例：每个维度有自己的 `World`、驻留区块、发布缓存与脏集，
//! 玩家、会话账本、背包、授权与交接日志仍由宿主共用。
//!
//! 模拟线程一次只处理一个维度，所以用换入换出：[`AuthorityState::in_dim`] 把目标维度的
//! 字段换进状态里运行闭包，再原样换回。主维度的字段平时就在状态里，没有任何额外开销。

use super::AuthorityState;
use crate::sync::{Entity, Publication};
use anyhow::{anyhow, Result};
use mw_runtime::World;
use mw_world::ChunkPos;
use mw_worldgen::dimension::DimensionId;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, RwLock};

/// 发布缓存：区块位置到已编码场景。
pub(crate) type Pubs = Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>;

/// 一个维度独有的模拟状态。
pub(in crate::authority) struct DimSlot {
    pub(super) world: World,
    pub(super) resident: VecDeque<ChunkPos>,
    pub(super) last_in_window: BTreeMap<ChunkPos, u64>,
    pub(super) force_loaded: BTreeSet<ChunkPos>,
    pub(super) dirty_chunks: BTreeSet<ChunkPos>,
    pub(super) load_tickets: crate::authority::load_tickets::TicketHost,
    pub(super) publish_dirty: BTreeSet<ChunkPos>,
    pub(super) published_drops: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    pub(super) published_beams: super::beams::Beams,
    pub(super) chunk_revs: BTreeMap<[i32; 3], u64>,
    pub(super) last_terrain_rev: u64,
    pub(super) last_drops_rev: u64,
    pub(super) encoded_chunks: u64,
    pub(super) publications: Pubs,
    /// 该维度的容器状态：箱子按坐标属于所在维度，维度之间互不串用。
    pub(super) chests: crate::authority::chests::ChestHost,
    /// 该维度的生物、环境与物理。
    pub(super) wildlife: crate::authority::wildlife::Wildlife,
    /// 该维度的信号电路。
    pub(super) circuit: crate::authority::circuit::CircuitHost,
    /// 该维度的附着空间。
    pub(super) decks: crate::authority::decks::Decks,
    /// 该维度的普通世界掉落碰撞场。
    pub(super) drop_field: crate::authority::drop_field::ServerDropField,
    /// 该维度的附着空间掉落解析器。
    pub(super) space_drops: crate::authority::drop_space::ServerSpaceDrops,
    /// 该维度的掉落物模拟距离门控。
    pub(super) drop_sim_gate: mw_mod_drops::SimGate,
    /// 该维度叠加的外部强制加载区块集合。
    pub(super) forced_sim_chunks: BTreeSet<ChunkPos>,
    /// 该维度的工厂线：机器按坐标属于所在维度，各维度有自己的工厂状态与域修订。
    pub(super) factory: Option<crate::authority::factory::FactoryHost>,
}

impl DimSlot {
    pub(super) fn new(
        world: World,
        publications: Pubs,
        chests: crate::authority::chests::ChestHost,
        wildlife: crate::authority::wildlife::Wildlife,
        (circuit, decks, load_tickets): (
            crate::authority::circuit::CircuitHost,
            crate::authority::decks::Decks,
            crate::authority::load_tickets::TicketHost,
        ),
        factory: Option<crate::authority::factory::FactoryHost>,
        (drop_field, space_drops): (
            crate::authority::drop_field::ServerDropField,
            crate::authority::drop_space::ServerSpaceDrops,
        ),
    ) -> Self {
        Self {
            last_terrain_rev: world.revision(super::TERRAIN_ID).unwrap_or(0),
            last_drops_rev: world.revision(super::DROPS_ID).unwrap_or(0),
            world,
            resident: VecDeque::new(),
            last_in_window: BTreeMap::new(),
            force_loaded: BTreeSet::new(),
            dirty_chunks: BTreeSet::new(),
            load_tickets,
            publish_dirty: BTreeSet::new(),
            published_drops: BTreeMap::new(),
            published_beams: BTreeMap::new(),
            chunk_revs: BTreeMap::new(),
            encoded_chunks: 0,
            publications,
            chests,
            wildlife,
            circuit,
            decks,
            drop_field,
            space_drops,
            drop_sim_gate: mw_mod_drops::SimGate::new(),
            forced_sim_chunks: BTreeSet::new(),
            factory,
        }
    }
}

impl AuthorityState {
    fn swap_slot(&mut self, slot: &mut DimSlot) {
        use std::mem::swap;
        swap(&mut self.world, &mut slot.world);
        swap(&mut self.resident, &mut slot.resident);
        swap(&mut self.last_in_window, &mut slot.last_in_window);
        swap(&mut self.force_loaded, &mut slot.force_loaded);
        swap(&mut self.dirty_chunks, &mut slot.dirty_chunks);
        swap(&mut self.load_tickets, &mut slot.load_tickets);
        swap(&mut self.publish_dirty, &mut slot.publish_dirty);
        swap(&mut self.published_drops, &mut slot.published_drops);
        swap(&mut self.published_beams, &mut slot.published_beams);
        swap(&mut self.chunk_revs, &mut slot.chunk_revs);
        swap(&mut self.last_terrain_rev, &mut slot.last_terrain_rev);
        swap(&mut self.last_drops_rev, &mut slot.last_drops_rev);
        swap(&mut self.encoded_chunks, &mut slot.encoded_chunks);
        swap(&mut self.publications, &mut slot.publications);
        swap(&mut self.chests, &mut slot.chests);
        swap(&mut self.wildlife, &mut slot.wildlife);
        swap(&mut self.circuit, &mut slot.circuit);
        swap(&mut self.decks, &mut slot.decks);
        swap(&mut self.drop_field, &mut slot.drop_field);
        swap(&mut self.space_drops, &mut slot.space_drops);
        swap(&mut self.drop_sim_gate, &mut slot.drop_sim_gate);
        swap(&mut self.forced_sim_chunks, &mut slot.forced_sim_chunks);
        swap(&mut self.factory, &mut slot.factory);
    }

    /// 容器差量对应的日志部分；额外维度的域名带 `@维度标识`。
    pub(in crate::authority) fn chest_part(
        &self,
        stage: &mw_mod_containers::ContainersStage,
    ) -> Option<crate::authority::handoff_hook::Part> {
        self.chests.part(stage).map(|mut part| {
            part.name = qualify(&part.name, &self.cur_dim);
            part
        })
    }

    /// 工厂差量对应的日志部分；额外维度的域名带 `@维度标识`。
    pub(in crate::authority) fn factory_part(
        &self,
        stage: &mw_mod_factory::FactoryStage,
    ) -> Option<crate::authority::handoff_hook::Part> {
        self.factory.as_ref()?.part(stage).map(|mut part| {
            part.name = qualify(&part.name, &self.cur_dim);
            part
        })
    }

    /// 当前维度的出生点（脚下方块坐标）：主维度取世界元数据，额外维度取维度定义，可能没有。
    pub(in crate::authority) fn spawn_point(&self) -> Option<[i64; 3]> {
        if self.cur_dim.is_main() {
            self.spawn
        } else {
            self.dim_spawns.get(&self.cur_dim).copied()
        }
    }

    /// 已建成实例的额外维度，升序。
    pub(in crate::authority) fn extra_dims(&self) -> Vec<DimensionId> {
        self.parked.keys().cloned().collect()
    }

    /// 在维度 `dim` 的模拟实例上运行 `f`。该维度没有实例时返回错误，`f` 不运行。
    pub(in crate::authority) fn in_dim<R>(
        &mut self,
        dim: &DimensionId,
        f: impl FnOnce(&mut Self) -> R,
    ) -> Result<R> {
        if *dim == self.cur_dim {
            return Ok(f(self));
        }
        // 没有实例的维度对请求方就是被拒绝，与门禁里“未挂载”的表现一致。
        let mut slot = self
            .parked
            .remove(dim)
            .ok_or(crate::RequestError::Rejected)?;
        self.swap_slot(&mut slot);
        let prev = std::mem::replace(&mut self.cur_dim, dim.clone());
        let out = f(self);
        self.cur_dim = prev;
        self.swap_slot(&mut slot);
        // 换回后 `slot` 里是 `dim` 自己的字段，按它的标识重新停放。
        self.parked.insert(dim.clone(), slot);
        Ok(out)
    }
}

/// 日志里世界域的名字：主维度保持原名，额外维度加 `@维度标识`。标识字符集不含 `@`。
pub(in crate::authority) fn qualify(domain: &str, dim: &DimensionId) -> String {
    if dim.is_main() {
        domain.to_owned()
    } else {
        format!("{domain}@{}", dim.as_str())
    }
}

/// [`qualify`] 的逆：拆出域名与维度。维度标识无效时报错。
pub(in crate::authority) fn split_qualified(name: &str) -> Result<(&str, DimensionId)> {
    match name.split_once('@') {
        None => Ok((name, DimensionId::main())),
        Some((domain, dim)) => Ok((domain, DimensionId::parse(dim).map_err(|e| anyhow!(e))?)),
    }
}

/// 额外维度对服务端宿主之外的可见部分：发布缓存与区块来源。
pub(crate) struct DimHandle {
    pub(crate) pubs: Pubs,
    pub(in crate::authority) loader: Arc<crate::authority::service::loader::Loader>,
}

/// 开服结果：状态、线程预算、玩法包信息与各额外维度的对外句柄。
pub(in crate::authority) type Built = (
    AuthorityState,
    mw_runtime::ThreadBudget,
    crate::authority::packs::PackInfo,
    BTreeMap<DimensionId, DimHandle>,
);

impl AuthorityState {
    // 离场事件可能在主维度处理，也可能在切换维度时处理。每个维度只查此玩家的许可。
    pub(in crate::authority) fn close_frequency_windows(&mut self, player: u64) {
        if let Some(host) = &mut self.factory {
            host.close_frequency_window(player);
        }
        for slot in self.parked.values_mut() {
            if let Some(host) = &mut slot.factory {
                host.close_frequency_window(player);
            }
        }
    }

    pub(in crate::authority) fn mark_chunk_dirty(&mut self, pos: ChunkPos) {
        // 正常地形写入和日志重做共用此处。先撤已拆除的入口，再允许同刻的下一次访问。
        if let Some(host) = &mut self.factory {
            host.reconcile_frequency_chunk(&self.world, pos);
        }
        self.dirty_chunks.insert(pos);
        self.publish_dirty.insert(pos);
        let rev = self.chunk_revs.entry([pos.x, pos.y, pos.z]).or_insert(0);
        *rev = rev.saturating_add(1);
    }
}
