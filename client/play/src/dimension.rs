//! 维度实例表：宿主按维度各持有一份地形流、玩法状态、流体、下落与生物。
//!
//! 对应 `docs/design/foundation/dimensions.md` 第 9 节第 5 步。坐标仍是三维，不带维度；
//! 同一坐标在不同维度互不影响，靠“每个维度一个独立实例”隔离。玩家、背包、存档目录、
//! 注册表、时钟与环境不属于实例，仍由宿主持有。
//!
//! 活动实例直接放在宿主的字段里，借用拆分与单维度时代一致；其余实例停放在表中，
//! [`DimensionTable::switch_to`] 只交换两者，不重建任何东西。

use crate::actors::ActorsState;
use crate::falling::Falling;
use crate::fluids::Fluids;
use crate::host::Host;
use crate::pack::PackConfig;
use crate::production::PlayState;
use crate::saving::Saving;
use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{ChunkSource, GreedyMesher, Registry};
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 一个维度的全部按坐标索引的运行时状态。
pub struct DimensionInstance {
    pub(crate) streamer: ChunkStreamer,
    /// 单机为本地模拟；远程局只保留界面可读的目录，不建本地模拟循环。
    pub(crate) simulation: Host,
    pub(crate) fluids: Fluids,
    pub(crate) falling: Falling,
    pub(crate) actors: ActorsState,
}

impl DimensionInstance {
    /// 按已解析的注册表、区块来源与玩法包配置造一个全新实例。
    ///
    /// 单机读档、远程联机和额外维度共用这一入口；`saving` 为 `None` 时不读存档。
    pub(crate) fn open(
        registry: &Arc<Registry>,
        seed: i64,
        mut saving: Option<&mut Saving>,
        config: PackConfig,
        source: Arc<dyn ChunkSource + Send + Sync>,
        cfg: StreamConfig,
        slot_of: mw_stream::SlotMap,
    ) -> Result<Self, String> {
        let simulation = PlayState::open(registry, seed, saving.as_deref_mut(), config)?;
        let actors = ActorsState::open(
            seed,
            saving.as_deref(),
            &simulation.state().packs,
            simulation.now_ms(),
        )?;
        let streamer = ChunkStreamer::new(source, registry.clone(), Arc::new(GreedyMesher), cfg)
            .with_slots(slot_of);
        Ok(Self {
            streamer,
            simulation: Host::Local(Box::new(simulation)),
            fluids: Default::default(),
            falling: Default::default(),
            actors,
        })
    }
}

impl DimensionInstance {
    /// 远程局的实例：玩法规则在服务端，本地只有界面可读的目录，不建本地模拟循环。
    pub(crate) fn remote(
        registry: &Arc<Registry>,
        simulation: Host,
        source: Arc<dyn ChunkSource + Send + Sync>,
        cfg: StreamConfig,
        slot_of: mw_stream::SlotMap,
    ) -> Result<Self, String> {
        let actors = ActorsState::open(0, None, &simulation.state().packs, simulation.now_ms())?;
        let streamer = ChunkStreamer::new(source, registry.clone(), Arc::new(GreedyMesher), cfg)
            .with_slots(slot_of);
        Ok(Self {
            streamer,
            simulation,
            fluids: Default::default(),
            falling: Default::default(),
            actors,
        })
    }
}

/// 维度实例表：一个活动标识加若干停放实例。活动实例本体在宿主字段里。
pub struct DimensionTable {
    active: DimensionId,
    parked: BTreeMap<DimensionId, DimensionInstance>,
}

impl DimensionTable {
    /// 只含主维度的表。
    pub(crate) fn new() -> Self {
        Self {
            active: DimensionId::main(),
            parked: BTreeMap::new(),
        }
    }

    /// 当前活动维度。
    pub fn active(&self) -> &DimensionId {
        &self.active
    }

    /// 全部维度（活动加停放），按标识排序。
    pub fn ids(&self) -> Vec<DimensionId> {
        let mut ids: Vec<_> = self.parked.keys().cloned().collect();
        ids.push(self.active.clone());
        ids.sort();
        ids
    }

    /// 表里是否有该维度。
    pub fn contains(&self, id: &DimensionId) -> bool {
        *id == self.active || self.parked.contains_key(id)
    }

    /// 登记一个停放实例；标识已存在时拒绝。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn park(&mut self, id: DimensionId, inst: DimensionInstance) -> Result<(), String> {
        if self.contains(&id) {
            return Err(format!("维度已存在：{}", id.as_str()));
        }
        self.parked.insert(id, inst);
        Ok(())
    }

    /// 把 `live`（当前活动实例）换成 `id` 的停放实例，原活动实例停放。
    pub(crate) fn switch_to(
        &mut self,
        id: &DimensionId,
        live: &mut DimensionInstance,
    ) -> Result<(), String> {
        if *id == self.active {
            return Ok(());
        }
        let Some(mut next) = self.parked.remove(id) else {
            return Err(format!("没有这个维度：{}", id.as_str()));
        };
        std::mem::swap(live, &mut next);
        let prev = std::mem::replace(&mut self.active, id.clone());
        self.parked.insert(prev, next);
        Ok(())
    }
}
