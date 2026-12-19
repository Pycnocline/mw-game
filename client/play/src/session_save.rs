//! 会话的立刻存档：区块、玩家位置，以及各持有者的状态域。

use crate::game::VoxelGame;
use mw_save::{save_all, EnvironmentSave};

impl VoxelGame {
    /// 由宿主接管自动存档：到期时 `FrameOutput::autosave_due` 为真，不再由本包单独写盘，
    /// 避免世界与玩家背包、生命、饮食、路标不同步。
    pub fn set_manual_autosave(&mut self, on: bool) {
        self.manual_autosave = on;
    }

    /// 借用当前会话唯一持锁的存档存储；没有存档目录时返回 `None`。
    pub fn with_save_store<R>(&mut self, f: impl FnOnce(&mut mw_save::DirStore) -> R) -> Option<R> {
        self.saving.as_ref().map(|s| s.with_store(f))
    }

    /// 立刻存档：改过的区块、玩家位置、元数据。没有存档目录时什么也不做。
    pub fn save(&mut self) -> Result<(), String> {
        let modified = self.streamer.take_modified();
        let feet = self.player.body.pos;
        let respawn = self.life.respawn;
        let respawn_bed = self.life.respawn_bed;
        let env_save = EnvironmentSave(self.env.env.clone());
        match self.saving.as_mut() {
            Some(s) => s.save(modified, feet, respawn, respawn_bed, |store| {
                let mut problems = self.simulation.save(store);
                for (domain, err) in save_all(store, &[&env_save]) {
                    problems.push(format!("{domain}：{err}"));
                }
                if let Err(e) = self.actors.save(store) {
                    problems.push(format!("{}：{e}", crate::actors_save::ACTORS_DOMAIN));
                }
                problems
            }),
            None => Ok(()),
        }
    }
}
