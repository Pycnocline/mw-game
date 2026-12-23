//! 维度实例表：宿主按维度各持有一份地形流、玩法状态、物理（流体、下落与支撑）与生物。
//!
//! 对应 `docs/design/foundation/dimensions.md` 第 9 节第 5 步。坐标仍是三维，不带维度；
//! 同一坐标在不同维度互不影响，靠“每个维度一个独立实例”隔离。玩家、背包、存档目录、
//! 注册表、时钟与环境不属于实例，仍由宿主持有。
//!
//! 活动实例直接放在宿主的字段里，借用拆分与单维度时代一致；其余实例停放在表中，
//! [`DimensionTable::switch_to`] 只交换两者，不重建任何东西。

use crate::actors::ActorsState;
use crate::dimension_make::DimMaker;
use crate::host::Host;
use crate::pack::PackConfig;
use crate::pack_factory::PackFactory;
use crate::physics_host::Physics;
use crate::production::PlayState;
use crate::saving::Saving;
use mw_scene::voxel::slots::TextureSlots;
use mw_stream::{ChunkStreamer, SlotMap, StreamConfig};
use mw_world::{ChunkSource, Registry};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::Palette;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 一个维度的全部按坐标索引的运行时状态。
pub struct DimensionInstance {
    pub(crate) dim_id: String,
    pub(crate) streamer: ChunkStreamer,
    /// 按列查地区降水种类。
    pub(crate) precipitation: crate::precipitation::Lookup,
    /// 单机为本地模拟；远程局只保留界面可读的目录，不建本地模拟循环。
    pub(crate) simulation: Host,
    pub(crate) physics: Physics,
    pub(crate) actors: ActorsState,
    /// 箱子域的页账本。
    pub(crate) chest_pages: mw_save::paged::PageLedger,
    /// 区域建造器的撤销记录与剩余电量，远程局为空。
    pub(crate) area: mw_packs::area::AreaTool,
    /// 砂床与手艺簿，远程局为空。
    pub(crate) casting: mw_casting::Beds,
    pub(crate) village: mw_village::VillageState,
    /// 远行舱在本维度这一端的位置，远程局为空。
    pub(crate) voyage: mw_voyage::station::Station,
    /// 信号电路，远程局为空。
    pub(crate) circuit: crate::circuit::Circuits,
    /// 附着空间（大环等），远程局为空。
    pub(crate) spaces: crate::spaces::SpaceHost,
    /// 没做完的工程，远程局为空。
    pub(crate) works: crate::works::Works,
    /// 有立体造型的机器，画面用。
    pub(crate) rigs: crate::rig_stands::RigStands,
    /// 载具和大环上的，位置记成口袋坐标。
    pub(crate) deck_rigs: crate::rig_stands::RigStands,
    /// 指挥视角的切面。
    pub(crate) cut: crate::cutaway::Cut,
}

impl DimensionInstance {
    /// 按已解析的注册表、区块来源与玩法包配置造一个全新实例。
    ///
    /// 单机读档、远程联机和额外维度共用这一入口；`saving` 为 `None` 时不读存档。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open(
        registry: &Arc<Registry>,
        seed: i64,
        dim_id: &str,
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
        let physics = Physics::open(saving.as_deref(), simulation.now_ms());
        #[cfg(feature = "factory")]
        let mesher = crate::plates::mesher(simulation.state().models.as_ref());
        #[cfg(not(feature = "factory"))]
        let mesher: Arc<dyn mw_world::ChunkMesher + Send + Sync> = Arc::new(mw_world::GreedyMesher);
        let mesher = crate::water_tone::wrap(mesher, registry.as_ref(), seed);
        let mesher = crate::water_tone::wrap_remote(mesher, registry.as_ref(), source.clone());
        let cut = crate::cutaway::Cut::default();
        let mesher = cut.wrap(mesher);
        let precipitation = crate::precipitation::local(seed);
        let mut streamer =
            ChunkStreamer::new(source, registry.clone(), mesher, cfg).with_slots(slot_of.clone());
        streamer.set_clean_cache_dim(dim_id, seed);
        Ok(Self {
            dim_id: dim_id.to_owned(),
            cut,
            chest_pages: Default::default(),
            area: crate::area_tool::open(saving.as_deref()),
            casting: crate::casting::open(saving.as_deref()),
            village: crate::village::open(saving.as_deref()),
            voyage: crate::voyage::open(saving.as_deref()),
            circuit: crate::circuit::Circuits::open(registry, saving.as_deref()),
            spaces: crate::spaces::SpaceHost::open(
                registry,
                saving.as_deref(),
                slot_of,
                dim_id,
                simulation.now_ms(),
            )?,
            works: crate::works::Works::open(registry, saving.as_deref()),
            rigs: Default::default(),
            deck_rigs: Default::default(),
            streamer,
            precipitation,
            simulation: Host::Local(Box::new(simulation)),
            physics,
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
        mut cfg: StreamConfig,
        slot_of: mw_stream::SlotMap,
    ) -> Result<Self, String> {
        cfg.clean_cache_bytes = 0;
        let actors = ActorsState::open(0, None, &simulation.state().packs, simulation.now_ms())?;
        #[cfg(feature = "factory")]
        let mesher = crate::plates::mesher(simulation.state().models.as_ref());
        #[cfg(not(feature = "factory"))]
        let mesher: Arc<dyn mw_world::ChunkMesher + Send + Sync> = Arc::new(mw_world::GreedyMesher);
        let spaces = crate::spaces::SpaceHost::remote(registry, slot_of.clone())?;
        let precipitation = crate::precipitation::remote(source.clone());
        let streamer =
            ChunkStreamer::new(source, registry.clone(), mesher, cfg).with_slots(slot_of);
        Ok(Self {
            dim_id: DimensionId::main().as_str().to_owned(),
            chest_pages: Default::default(),
            area: Default::default(),
            casting: Default::default(),
            village: Default::default(),
            voyage: Default::default(),
            circuit: Default::default(),
            spaces,
            works: Default::default(),
            rigs: Default::default(),
            deck_rigs: Default::default(),
            cut: Default::default(),
            streamer,
            precipitation,
            physics: Physics::fresh(simulation.now_ms()),
            simulation,
            actors,
        })
    }
}

/// 维度实例表：一个活动标识加若干停放实例。活动实例本体在宿主字段里。
pub struct DimensionTable {
    active: DimensionId,
    parked: BTreeMap<DimensionId, DimensionInstance>,
    /// 额外维度的定义，按创建顺序，即写进存档维度表的顺序。
    defs: Vec<DimensionDef>,
    /// 造额外维度的材料；测试里直接登记实例的表没有它。
    maker: Option<DimMaker>,
    /// 换维的登记表、各维度的上次位置、落点搜索与待移除网格。
    pub(crate) travel: crate::dimension_travel::Travel,
}

impl DimensionTable {
    /// 只含主维度的表。
    pub(crate) fn new() -> Self {
        Self {
            active: DimensionId::main(),
            parked: BTreeMap::new(),
            defs: Vec::new(),
            maker: None,
            travel: Default::default(),
        }
    }

    /// 带造额外维度材料的表：调色板、玩法包开关、世界种子、流式参数与贴图槽位映射。
    pub(crate) fn for_game(
        palette: Palette,
        config: &PackConfig,
        seed: i64,
        cfg: &StreamConfig,
        slots: &Arc<TextureSlots>,
    ) -> Self {
        let slots = slots.clone();
        let slot_of: SlotMap = Arc::new(move |id| slots.slot(id));
        let packs = PackFactory::flags_of(config);
        let mut table = Self {
            maker: Some(DimMaker::new(palette, packs, seed, cfg.clone(), slot_of)),
            ..Self::new()
        };
        table.travel.registry = crate::voyage::dimensions();
        table
    }

    pub(crate) fn maker(&self) -> Option<&DimMaker> {
        self.maker.as_ref()
    }

    /// 额外维度的定义，按创建顺序。
    pub fn defs(&self) -> &[DimensionDef] {
        &self.defs
    }

    /// 登记一个新建维度：定义进维度表，实例停放。标识已存在时拒绝。
    pub(crate) fn register(
        &mut self,
        def: DimensionDef,
        inst: DimensionInstance,
    ) -> Result<(), String> {
        self.park(def.id.clone(), inst)?;
        self.defs.push(def);
        Ok(())
    }

    /// 是否有停放实例。
    pub(crate) fn has_parked(&self) -> bool {
        !self.parked.is_empty()
    }

    /// 某个停放实例的模拟时刻。
    pub(crate) fn parked_now_ms(&self, id: &DimensionId) -> Option<u64> {
        self.parked.get(id).map(|i| i.simulation.now_ms())
    }

    /// 全部停放实例，按标识排序。
    pub(crate) fn parked_mut(
        &mut self,
    ) -> impl Iterator<Item = (&DimensionId, &mut DimensionInstance)> {
        self.parked.iter_mut()
    }

    /// 当前活动维度。
    pub fn active(&self) -> &DimensionId {
        &self.active
    }

    /// 活动维度的存档命名空间：主维度是 `None`，额外维度是 `FileSlug`。
    pub(crate) fn scope_slug(&self) -> Option<String> {
        (!self.active.is_main()).then(|| self.active.file_slug())
    }

    /// 全部维度（活动加停放），按标识排序。
    pub fn ids(&self) -> Vec<DimensionId> {
        let mut ids: Vec<_> = self.parked.keys().cloned().collect();
        ids.push(self.active.clone());
        ids.sort();
        ids
    }

    /// 联机时权威端决定玩家所在的维度，本端只有一个实例可换：只改活动标识，让随活动维度
    /// 切换的叠加层数据（小地图缓存、路标）跟着换。
    pub(crate) fn relabel_active(&mut self, id: DimensionId) {
        self.active = id;
    }

    /// 表里是否有该维度。
    pub fn contains(&self, id: &DimensionId) -> bool {
        *id == self.active || self.parked.contains_key(id)
    }

    /// 登记一个停放实例；标识已存在时拒绝。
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
