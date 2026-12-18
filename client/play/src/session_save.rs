//! 会话的立刻存档：区块、玩家位置，以及各持有者的状态域。

use crate::game::VoxelGame;

impl VoxelGame {
    /// 立刻存档：改过的区块、玩家位置、元数据。没有存档目录时什么也不做。
    pub fn save(&mut self) -> Result<(), String> {
        let modified = self.streamer.take_modified();
        let feet = self.player.body.pos;
        match self.saving.as_mut() {
            Some(s) => s.save(modified, feet, |store| self.simulation.save(store)),
            None => Ok(()),
        }
    }
}
