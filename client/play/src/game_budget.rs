//! 游戏局线程预算：按世界配置钳制模拟线程数，并提供带预算开局的入口。

use crate::game::VoxelGame;
use crate::pack::PackConfig;
use mw_runtime::profile::WorldProfile;
use mw_runtime::ThreadBudget;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use std::path::PathBuf;

/// 根据实际世界配置钳制线程预算。稳定世界强制将 `sim` 钳制为 `1`。
pub(crate) fn effective_budget(
    profile: &WorldProfile,
    requested: Option<ThreadBudget>,
    cfg_threads: usize,
) -> ThreadBudget {
    let mut b = requested.unwrap_or(ThreadBudget {
        sim: 1,
        chunks: cfg_threads.max(1),
        reserved: 1,
    });
    b.chunks = b.chunks.max(1);
    b.reserved = b.reserved.max(1);
    b.sim = if profile.sim.sharded() {
        b.sim.max(1)
    } else {
        1
    };
    b
}

impl VoxelGame {
    /// 同 [`Self::open_profile`]，另指定本次会话的线程预算（稳定世界会强制 `sim = 1`）。
    pub fn open_profile_with_budget(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
        profile: WorldProfile,
        budget: ThreadBudget,
    ) -> Result<Self, String> {
        let cfg_threads = cfg.threads;
        let mut game =
            Self::open_with_packs(models, save_dir, seed, cfg, profile, PackConfig::default())?;
        game.budget = effective_budget(&game.profile, Some(budget), cfg_threads);
        Ok(game)
    }

    /// 本次会话生效的线程预算（稳定世界的 `sim` 恒为 `1`）。
    pub fn thread_budget(&self) -> ThreadBudget {
        self.budget
    }
}
