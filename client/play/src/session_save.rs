//! 会话的立刻存档、自动存档推进与诊断提示汇总：区块、玩家位置及各持有者状态域。

use crate::game::VoxelGame;
use crate::SaveNotice;
use mw_save::{save_all, EnvironmentSave};
use mw_world::{Chunk, ChunkPos};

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
        if self.saving.is_some() {
            self.settle_container_changes();
        }
        let Some(s) = self.saving.as_mut() else {
            return Ok(());
        };
        s.defer_eviction_flush();
        // 两域全部编码通过后再取走脏区块或执行任何域写入。
        let base = &self.dim.simulation.state().base;
        crate::container_migration::validate_positions(&base.chests, &base.furnaces)?;
        let chests = crate::chests_save::encode(&base.chests)?;
        let furnaces = crate::furnaces_save::encode(&base.furnaces, &base.items)?;
        let modified = self.dim.streamer.take_modified();
        let feet = self.player.body.pos;
        let respawn = self.life.respawn;
        let respawn_bed = self.life.respawn_bed;
        let env_save = EnvironmentSave(self.env.env.clone());
        let snapshot = crate::saving_packs::PackSnapshot {
            history: &self.saved_packs,
            plan: &self.pack_plan,
            profile: &self.profile,
        };
        s.save_with_packs(
            modified,
            feet,
            respawn,
            respawn_bed,
            Some(snapshot),
            |store| {
                use mw_save::StateStore;
                for (key, data) in [("chests", chests), ("furnaces", furnaces)] {
                    if let Err(e) = store.write_state(key, &data) {
                        return vec![format!("{key}：{e}")];
                    }
                }
                let mut problems = self.dim.simulation.save(store);
                for (domain, err) in save_all(store, &[&env_save]) {
                    problems.push(format!("{domain}：{err}"));
                }
                if let Err(e) = self.dim.actors.save(store) {
                    problems.push(format!("{}：{e}", crate::actors_save::ACTORS_DOMAIN));
                }
                problems
            },
        )
    }

    // 两帧之间也可保存，例如指令把箱子换成熔炉后立即退回标题。
    // 只结算旧容器。下帧仍分派事件，已移除的存储不会再次掉落。
    fn settle_container_changes(&mut self) {
        let world = self.dim.streamer.world();
        let simulation = &mut self.dim.simulation;
        use crate::base_state::{CHESTS_ID, FURNACES_ID};
        let events = world.pending_events();
        if !events
            .iter()
            .any(|e| matches!(e, mw_world::WorldEvent::BlockChanged { .. }))
        {
            return;
        }
        let mut drops = Vec::new();
        if let Some(state) = simulation.edit(CHESTS_ID) {
            drops.extend(state.base.chests.on_events(world, events));
        }
        if let Some(state) = simulation.edit(FURNACES_ID) {
            drops.extend(state.base.furnaces.on_events(world, events));
        }
        if !drops.is_empty() {
            if let Some(state) = simulation.edit(mw_mod_drops::DROPS_ID) {
                state
                    .base
                    .loose
                    .drop_from_machines(&state.base.items, drops);
            }
        }
    }

    /// 进世界时可提前取走开档告警，否则它们随下一帧的存档通知发出。
    pub fn take_save_notices(&mut self) -> Vec<SaveNotice> {
        self.saving
            .as_mut()
            .map(|s| s.take_notices())
            .unwrap_or_default()
    }

    /// 当前启用的运行时模块与已挂载玩法包标识列表（已排序，不含已停用模块）。
    pub fn enabled_modules(&self) -> Vec<String> {
        let mut modules = self.dim.simulation.enabled_modules();
        for pack in &self.dim.simulation.state().packs {
            let id = pack.id().to_owned();
            if !modules.contains(&id) {
                modules.push(id);
            }
        }
        modules.sort();
        modules
    }

    /// 单帧末的卸载区块落盘、坏域/坏区域告警采集与自动存档检查。
    pub(crate) fn tick_saving(
        &mut self,
        evicted: Vec<(ChunkPos, Chunk)>,
        dt: f32,
    ) -> (bool, Vec<SaveNotice>) {
        let Some(s) = self.saving.as_mut() else {
            return (false, Vec::new());
        };
        let eviction = s.evicted(evicted);
        let mut notices = s.take_notices();
        if let Err(e) = eviction {
            notices.push(SaveNotice::EvictionFailed(e));
        }
        let due = s.due(dt);
        if due && !self.manual_autosave {
            if let Err(e) = self.save() {
                notices.push(SaveNotice::AutosaveFailed(e));
            }
        }
        (due && self.manual_autosave, notices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_save::{DirStore, SaveError, StateStore};
    use mw_stream::StreamConfig;
    use mw_world::BlockId;
    use std::fs;

    #[test]
    fn batch_commit_failures_reach_both_save_notice_paths() {
        let root = std::env::temp_dir().join(format!("mw-save-batch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..StreamConfig::default()
        };
        let mut game = VoxelGame::open(Some(root.clone()), 2026, cfg).unwrap();
        let dir = root.join("generations");
        // 只替换测试中的存储，独立于新建世界当前的默认布局。
        game.saving.as_ref().unwrap().with_store(|s| {
            *s = DirStore::create_generational(&dir, game.registry(), s.meta().clone()).unwrap();
        });
        let blocker = dir.join("save.2.manifest.tmp");
        fs::create_dir(&blocker).unwrap();
        let begin = |s: &mut DirStore| {
            s.begin_batch();
            s.write_state("sample", b"pending").unwrap();
        };
        game.saving.as_ref().unwrap().with_store(begin);
        let chunk = (ChunkPos::new(0, 0, 0), Chunk::filled(BlockId(1)));
        let (_, notices) = game.tick_saving(vec![chunk], 0.);
        assert!(
            matches!(
                notices.as_slice(),
                [SaveNotice::EvictionFailed(SaveError::Io(_))]
            ),
            "{notices:?}"
        );

        game.saving.as_ref().unwrap().with_store(begin);
        let frame = game.frame(&mw_player::FrameInput::default(), 31.);
        assert!(frame
            .save_notices
            .iter()
            .any(|n| matches!(n, SaveNotice::AutosaveFailed(_))));
        assert!(!dir.join("save.2.manifest").exists());

        // 修复磁盘条件后仍能重试写入同一块，不因错误上报而清空脏区块。
        fs::remove_dir(blocker).unwrap();
        game.save().unwrap();
        let registry = game.registry_arc();
        drop(game);
        let reopened = DirStore::open(&dir, &*registry).unwrap();
        let chunk = reopened
            .read_checked(ChunkPos::new(0, 0, 0))
            .unwrap()
            .unwrap();
        assert!(chunk.iter().all(|(_, id)| id == BlockId(1)));
        let _ = fs::remove_dir_all(root);
    }
}
