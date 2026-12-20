//! 游戏局的只读入口和可选玩法包借出入口：模块未启用或已停用时返回 `None`。

use crate::game::VoxelGame;
use crate::survival::Bindings;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_player::Player;
use mw_stream::StreamStats;

impl VoxelGame {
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
    pub fn industry(&mut self) -> Option<&mut crate::industry::Industry> {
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
