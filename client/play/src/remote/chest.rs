//! 联机箱子：服务端的容器内容装进本机的箱子，窗口读的是这份副本。

use crate::VoxelGame;
use mw_mod_containers::Containers;
use mw_world::BlockPos;

impl VoxelGame {
    /// 把服务端 `chests` v3 编码里 `pos` 处的容器内容装进本机同一位置的箱子。
    /// 编码无法解码、该处没有容器、本机那一格不是箱子或格数不符时返回错误，本机箱子保持原样。
    pub fn install_remote_chest(&mut self, pos: BlockPos, data: &[u8]) -> Result<(), String> {
        let items = self.chests().items().clone();
        let contents = Containers::decode(data, items)?;
        let remote = contents
            .get([pos.x, pos.y, pos.z])
            .ok_or_else(|| "该处没有容器".to_string())?;
        let slots = remote.slots().to_vec();
        let shared = self
            .chest_at(pos)
            .ok_or_else(|| "该处不是箱子".to_string())?;
        let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
        if chest.restore_slots(slots) {
            Ok(())
        } else {
            Err("箱子格数不符".into())
        }
    }
}
