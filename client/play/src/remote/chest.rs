//! 联机箱子：服务端的容器内容装进本机的箱子，窗口读的是这份副本。

use crate::VoxelGame;
use mw_mod_containers::Containers;
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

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
        // 远程局没有可编辑的模拟器。只在收到本次权威内容时实例化窗口副本。
        let shared = if let Some(shared) = self.chest_at(pos) {
            shared
        } else {
            let block = self.window_block(pos).ok_or("该处不是箱子")?;
            let (size, cap) = self.chests().size_of(block).ok_or("该处不是箱子")?;
            if size != slots.len() {
                return Err("箱子格数不符".into());
            }
            let mut chest = crate::chests::Chest::new(size, self.chests().items().clone());
            chest.cap = cap;
            let shared = Arc::new(RwLock::new(chest));
            let life = self.remote_life.as_mut().ok_or("该处不是箱子")?;
            life.chest = Some((pos, block, shared.clone()));
            shared
        };
        let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
        if chest.restore_slots(slots) {
            Ok(())
        } else {
            Err("箱子格数不符".into())
        }
    }

    /// 取走上一帧准星指着的箱子。
    pub fn take_looked_chest(&mut self) -> Option<BlockPos> {
        self.remote_life.as_mut()?.looked_chest.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockRegistry, Chunk};

    #[test]
    fn remote_applies_only_authoritative_matching_slots_to_the_open_handle() {
        let mut game = super::super::tests::remote();
        let items = game.chests().items().clone();
        let at = BlockPos::new(1, 2, 3);
        let mut chunk = Chunk::default();
        chunk.set(at.local(), game.registry.lookup("base:chest").unwrap());
        game.apply_remote_chunk(at.chunk(), chunk);
        let contents = |slots, count| {
            let mut boxes = Containers::new(items.clone());
            let mut chest = mw_mod_containers::Chest::new(slots, items.clone());
            chest.set_slot(
                0,
                Some(mw_items::ItemStack::new(items.id("coal").unwrap(), count)),
            );
            boxes.insert([1, 2, 3], chest);
            boxes.encode().unwrap()
        };
        assert!(game.install_remote_chest(at, &contents(9, 1)).is_err());
        assert!(game.chest_at(at).is_none());
        game.install_remote_chest(at, &contents(27, 3)).unwrap();
        let opened = game.chest_at(at).unwrap();
        assert_eq!(opened.read().unwrap().total(), 3);
        game.install_remote_chest(at, &contents(27, 4)).unwrap();
        assert_eq!(opened.read().unwrap().total(), 4);
        assert!(game.install_remote_chest(at, &contents(9, 1)).is_err());
        assert_eq!(opened.read().unwrap().total(), 4);
        assert_eq!(game.chests().len(), 0, "权威副本不进入本地模拟");
        game.revoke_remote_scene(at.chunk());
        let mut chunk = Chunk::default();
        chunk.set(at.local(), game.registry.lookup("base:chest").unwrap());
        game.apply_remote_chunk(at.chunk(), chunk);
        assert!(game.chest_at(at).is_none(), "撤权后不能读到旧副本");
    }
}
