//! 远程联机局的维度实例构造，从 [`crate::dimension`] 拆出以控制单文件行数。

use crate::actors::ActorsState;
use crate::dimension::DimensionInstance;
use crate::host::Host;
use crate::physics_host::Physics;
use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{ChunkSource, Registry};
use mw_worldgen::dimension::DimensionId;
use std::sync::Arc;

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
            tickets: Default::default(),
            rigs: Default::default(),
            deck_rigs: Default::default(),
            cut: Default::default(),
            streamer,
            precipitation,
            physics: Physics::fresh(simulation.now_ms()),
            simulation,
            actors,
            forced_sim_chunks: Default::default(),
        })
    }
}
