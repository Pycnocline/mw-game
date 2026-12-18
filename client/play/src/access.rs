//! 游戏局的只读入口和借出入口：界面、存档借用内部部件。

use crate::game::VoxelGame;
use crate::industry::Industry;
use crate::survival::Bindings;
use crate::vault::VaultNet;
use mw_player::Player;
use mw_stream::StreamStats;

impl VoxelGame {
    pub fn stats(&self) -> StreamStats {
        self.streamer.stats()
    }

    /// 方块与物品的对应，界面生成创造背包时用。
    pub fn bindings(&self) -> &Bindings {
        &self.bindings
    }

    /// 世界里的机器。界面、存档借它读写机器库存。
    pub fn industry(&mut self) -> &mut Industry {
        &mut self
            .simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .expect("模块已安装")
            .industry
    }

    /// 世界里的库网。终端界面和盘架操作借它读写。
    pub fn vault(&mut self) -> &mut VaultNet {
        &mut self
            .simulation
            .edit(mw_mod_vault::VAULT_ID)
            .expect("模块已安装")
            .vault
    }

    pub fn player(&self) -> &Player {
        &self.player
    }
}
