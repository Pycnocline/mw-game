//! 游戏局的只读入口和可选玩法包借出入口：模块未启用或已停用时返回 `None`。

use crate::game::VoxelGame;
use crate::survival::Bindings;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_player::Player;
use mw_stream::StreamStats;

impl VoxelGame {
    /// 当前维度已加载区块的方块与光照常驻字节，供监控与基准使用。遍历全部区块，不要每帧调用。
    pub fn chunk_memory(&self) -> mw_world::WorldMemory {
        self.dim.streamer.world().memory()
    }

    /// 区块流统计信息。
    pub fn stats(&self) -> StreamStats {
        self.dim.streamer.stats()
    }

    /// 桌面背包和容器使用同一份物品及配方表，避免跨表解释数据句柄。
    pub fn shared_catalog(&self) -> (std::sync::Arc<ItemRegistry>, std::sync::Arc<RecipeRegistry>) {
        let base = &self.dim.simulation.state().base;
        (base.items.clone(), base.recipes.clone())
    }

    /// 底座持有的物品表。
    pub fn items(&self) -> &ItemRegistry {
        &self.dim.simulation.state().base.items
    }

    /// 底座持有的配方表。
    pub fn recipes(&self) -> &RecipeRegistry {
        &self.dim.simulation.state().base.recipes
    }

    /// 方块与物品的对应，界面生成创造背包时用。
    pub fn bindings(&self) -> &Bindings {
        &self.bindings
    }

    /// 世界里的机器。工厂包未启用或已停用时返回 `None`。
    #[cfg(feature = "factory")]
    pub fn industry(&mut self) -> Option<&mut crate::Industry> {
        Some(
            &mut self
                .dim
                .simulation
                .edit(mw_mod_machine::MACHINE_ID)?
                .factory
                .as_mut()?
                .industry,
        )
    }

    /// 右键工厂方块：探头转向，监控屏换台，其余交给工业线的使用处理者。返回是否用上了。
    #[cfg(feature = "factory")]
    pub(crate) fn use_factory_block(&mut self, pos: mw_world::BlockPos) -> bool {
        self.factory_state().is_some_and(|f| {
            f.rotate_camera(pos).unwrap_or(false) || f.cycle_monitor(pos).unwrap_or(false)
        }) || self.industry().is_some_and(|i| i.use_block(pos))
    }

    /// 整个工厂状态（站点型设备的入口）。工厂包未启用或已停用时返回 `None`。
    #[cfg(feature = "factory")]
    fn factory_state(&mut self) -> Option<&mut mw_factory_host::FactoryState> {
        self.dim
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)?
            .factory
            .as_mut()
    }

    /// 网页监控的探头清单。工厂包未启用或当前不在主维度时为空。
    #[cfg(feature = "factory")]
    pub fn cameras(&self) -> Vec<(mw_world::BlockPos, crate::CameraView)> {
        self.camera_factory().map_or_else(Vec::new, |f| f.cameras())
    }

    /// 视野盒里的机器和在途货物。
    #[cfg(feature = "factory")]
    pub fn camera_scene(&self, volume: &crate::CameraVolume) -> crate::CameraScene {
        self.camera_factory()
            .map_or_else(Default::default, |f| f.camera_scene(volume))
    }

    #[cfg(feature = "factory")]
    fn camera_factory(&self) -> Option<&mw_factory_host::FactoryState> {
        if !self.dims.active().is_main() {
            return None;
        }
        self.dim.simulation.state().factory.as_ref()
    }

    /// 世界里的库网。库网包未启用或已停用时返回 `None`。
    #[cfg(feature = "vault")]
    pub fn vault(&mut self) -> Option<&mut crate::vault::VaultNet> {
        self.dim
            .simulation
            .edit(mw_mod_vault::VAULT_ID)?
            .vault
            .as_mut()
    }

    /// 只读访问玩家状态。
    pub fn player(&self) -> &Player {
        &self.player
    }
}
