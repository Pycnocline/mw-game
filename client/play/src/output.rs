//! 一帧的结果。

use crate::dropped::Dropped;
#[cfg(feature = "factory")]
use crate::labeler_use::LabelRequest;
use crate::life::{Death, VitalsView};
use mw_player::{Camera, Hit, MiningEvent};
use mw_scene::voxel::ChunkMesh;
use mw_world::environment::EnvironmentView;
use mw_world::BlockPos;

/// 一帧的结果，交给渲染器和界面。
pub struct FrameOutput {
    pub camera: Camera,
    pub meshes: Vec<ChunkMesh>,
    pub removed: Vec<[i32; 3]>,
    pub target: Option<Hit>,
    pub mining: MiningEvent,
    /// 手持的方块，快捷栏当前格。
    pub holding: String,
    /// 本帧拆掉的机器还出的物品，交给背包。
    pub drops: Vec<Dropped>,
    /// 本帧右键打开的机器位置，交给机器界面。
    pub opened: Option<BlockPos>,
    /// 本帧右键打开的库网终端位置，交给终端界面。
    pub opened_vault: Option<BlockPos>,
    /// 本帧要提示玩家的话，例如“背包已满”。
    pub notices: Vec<String>,
    /// 本帧右键打开的箱子位置，交给箱子窗口。
    pub chest: Option<BlockPos>,
    /// 本帧右键打开的底座熔炉位置，交给熔炉窗口。
    pub furnace: Option<BlockPos>,
    /// 本帧右键了分拣管：交给名单窗口。
    #[cfg(feature = "factory")]
    pub sorter: Option<BlockPos>,
    /// 本帧手持面件右键了宿主的一个面：交给面件窗口。
    #[cfg(feature = "factory")]
    pub cover: Option<crate::sorter_api::cover::CoverTarget>,
    /// 本帧右键了储罐（单机也含基因实验室终端这类站点页）：单机直接开页，联机向服务端查询。
    #[cfg(feature = "factory")]
    pub tank: Option<BlockPos>,
    /// 手持打标器右键了管线：要给哪一格、用哪个标签打开选择器。
    #[cfg(feature = "factory")]
    pub label: Option<LabelRequest>,
    /// 生命值、氧气，画血条用。
    pub vitals: VitalsView,
    /// 本帧刚发生的死亡。
    pub died: Option<Death>,
    /// 自动存档到期，且宿主接管了存档（见 `VoxelGame::set_manual_autosave`）：
    /// 宿主应在本帧内同时保存世界与它自己持有的玩家状态。
    pub autosave_due: bool,
    /// 存档告警由宿主按当前语言逐条显示。
    pub save_notices: Vec<crate::SaveNotice>,
    /// 本帧右键了工作台：打开三乘三合成窗口。
    pub bench: bool,
    /// 本帧放下方块的位置，给放置音效用。
    pub placed: Option<BlockPos>,
    /// 本帧附着空间（载具、大环）里的方块挖掘、破坏或放置提示，给音效用。
    pub space_mining: Option<crate::spaces::SpaceBlockCue>,
    /// 本帧推进后的只读环境快照（时间相位与天气参数）。
    pub environment: EnvironmentView,
    /// 本帧的插值生物渲染实例。
    pub actors: Vec<mw_scene::voxel::actors::ActorRenderInstance>,
    /// 本帧统一表现事件（音效与粒子共用）。
    pub fx_events: Vec<crate::fx_events::FxEvent>,
}

impl crate::game::VoxelGame {
    /// 手持物的键（如 `base:stone`），空手为 `None`。
    pub(crate) fn holding_key(
        &self,
        s: Option<&crate::survival::Survival<'_>>,
        held: Option<mw_world::BlockId>,
    ) -> Option<String> {
        match s {
            Some(s) => s
                .inv
                .held()
                .map(|h| format!("base:{}", s.items.get(h.item).key)),
            None => held
                .and_then(|b| mw_world::BlockRegistry::def(self.registry(), b))
                .map(|d| d.name.clone()),
        }
    }

    /// 手持物的名字，给准星旁的提示用：生存看手持格，创造看快捷栏的方块。
    pub(crate) fn holding_name(
        &self,
        s: Option<&crate::survival::Survival<'_>>,
        held: Option<mw_world::BlockId>,
    ) -> String {
        match s {
            Some(s) => s.inv.held().map_or_else(String::new, |h| {
                crate::i18n::item_def_name(s.items.get(h.item))
            }),
            None => held
                .and_then(|b| {
                    let item = self.bindings().item_of(b)?;
                    Some(crate::i18n::item_def_name(
                        self.dim.simulation.state().base.items.get(item),
                    ))
                })
                .or_else(|| {
                    held.and_then(|b| mw_world::BlockRegistry::def(self.registry(), b))
                        .map(|d| d.name.clone())
                })
                .unwrap_or_default(),
        }
    }
}
