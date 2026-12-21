//! 会话的立刻存档、自动存档推进与诊断提示汇总：区块、玩家位置及各持有者状态域。

use crate::dimension_save::write_parked;
use crate::game::VoxelGame;
use crate::SaveNotice;
use mw_save::save_all;
use mw_world::{Chunk, ChunkPos};
use mw_worldgen::dimension::DimensionId;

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

    /// 开启后台写盘：存档只暂存并交给写盘线程，主线程不做区块编码和 fsync。
    /// 退出、手动存档用 [`VoxelGame::save`]（等落盘），自动存档用 [`VoxelGame::save_async`]。
    pub fn set_background_save(&mut self) -> Result<(), String> {
        match self.saving.as_ref() {
            Some(s) => s
                .with_store(|st| st.enable_background())
                .map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    /// 立刻存档：改过的区块、玩家位置、元数据，返回时已落盘。没有存档目录时什么也不做。
    pub fn save(&mut self) -> Result<(), String> {
        self.save_with(true)
    }

    /// 同 [`VoxelGame::save`]，但后台写盘模式下只交接不等待；失败留待下次自动重试，
    /// 上次提交失败会在这里返回错误。未开启后台写盘时与 `save` 相同。
    pub fn save_async(&mut self) -> Result<(), String> {
        self.save_with(false)
    }

    fn save_with(&mut self, durable: bool) -> Result<(), String> {
        if self.saving.is_none() || !self.dims.has_parked() {
            return self.save_main_view(durable, None);
        }
        self.save_multi(durable)
    }

    /// 存档。`self.dim` 必须是主维度实例；`active` 是玩家实际所在维度（多维世界才有）。
    pub(crate) fn save_main_view(
        &mut self,
        durable: bool,
        active: Option<&DimensionId>,
    ) -> Result<(), String> {
        if self.saving.is_some() {
            self.settle_container_changes();
        }
        let Some(s) = self.saving.as_mut() else {
            return Ok(());
        };
        s.defer_eviction_flush();
        // 全部维度的容器域编码通过后再取走脏区块或执行任何域写入。
        let enc = self.dim.encode_containers()?;
        let parked_enc = self
            .dims
            .parked_mut()
            .map(|(id, inst)| Ok((id.file_slug(), inst.encode_containers()?)))
            .collect::<Result<Vec<_>, String>>()?;
        let modified = self.dim.streamer.take_modified();
        let feet = self.player.body.pos;
        let respawn = self.life.respawn;
        let respawn_bed = self.life.respawn_bed;
        let env_save = self.env.save();
        let snapshot = crate::saving_packs::PackSnapshot {
            history: &self.saved_packs,
            plan: &self.pack_plan,
            profile: &self.profile,
        };
        let result = s.save_with_packs(
            modified,
            feet,
            respawn,
            respawn_bed,
            Some(snapshot),
            |store| {
                let mut problems = self.dim.write_domains(store, &enc);
                if let Err(e) = self.player_slot.write(store) {
                    problems.push(e);
                }
                for (domain, err) in save_all(store, &[&env_save]) {
                    problems.push(format!("{domain}：{err}"));
                }
                if let Some(active) = active {
                    let pin = &self.generator;
                    problems.extend(write_parked(
                        store,
                        &mut self.dims,
                        pin,
                        active,
                        &self.life.respawn_dim,
                        &parked_enc,
                    ));
                }
                problems
            },
        );
        match (result, durable) {
            (Ok(()), true) => s
                .with_store(|st| {
                    if st.is_background() {
                        st.barrier()
                    } else {
                        Ok(())
                    }
                })
                .map_err(|e| e.to_string()),
            (r, _) => r,
        }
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
        #[cfg(feature = "factory")]
        if let Some(state) = simulation.edit(mw_mod_machine::MACHINE_ID) {
            state.remove_frequency_entries(events);
        }
        let mut drops = Vec::new();
        if let Some(state) = simulation.edit(CHESTS_ID) {
            drops.extend(state.base.chests.on_events(world, events));
            crate::disposal::on_events(&mut state.base.disposals, self.registry.as_ref(), events);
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
        let slug = self.dims.scope_slug();
        let eviction = s.evicted_in(slug.as_deref(), evicted);
        let mut notices = s.take_notices();
        if let Err(e) = eviction {
            notices.push(SaveNotice::EvictionFailed(e));
        }
        let due = s.due(dt);
        if due && !self.manual_autosave {
            if let Err(e) = self.save_async() {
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

#[cfg(test)]
mod background_tests {
    use crate::game::VoxelGame;
    use mw_save::DirStore;
    use mw_stream::StreamConfig;
    use mw_world::Registry;

    #[test]
    fn background_autosave_hands_off_and_manual_save_waits_for_disk() {
        let dir = std::env::temp_dir().join(format!("mw-bg-play-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..StreamConfig::default()
        };
        let mut game = VoxelGame::open(Some(dir.clone()), 11, cfg).unwrap();
        game.set_background_save().unwrap();
        assert!(game.with_save_store(|s| s.is_background()).unwrap());
        game.save_async().unwrap();
        game.save().unwrap();
        // save() 返回时已落盘：不关游戏就能从另一个只读句柄读到当前代。
        let read = DirStore::open_readonly(&dir, &Registry::new()).unwrap();
        assert_eq!(
            read.generation(),
            game.with_save_store(|s| s.generation()).unwrap()
        );
        assert!(read.problems().is_empty());
        drop(game);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
