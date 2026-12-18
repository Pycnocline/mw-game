//! 会话的立刻存档：区块、玩家位置，以及各持有者的状态域。

use crate::game::VoxelGame;

impl VoxelGame {
    /// 立刻存档：改过的区块、玩家位置、元数据。没有存档目录时什么也不做。
    pub fn save(&mut self) -> Result<(), String> {
        let modified = self.streamer.take_modified();
        let feet = self.player.body.pos;
        let (industry, conduits) = (&mut self.industry, &mut self.conduits);
        let (containers, loose) = (&mut self.containers, &mut self.loose);
        let vault = &mut self.vault;
        match self.saving.as_mut() {
            Some(s) => s.save(modified, feet, |store| {
                let mut failed = industry.save_state(store);
                failed.extend(conduits.save_state(store));
                failed.extend(containers.save_state(store));
                failed.extend(loose.save_state(store));
                failed.extend(vault.save_state(store, industry.items()));
                failed
            }),
            None => Ok(()),
        }
    }
}
