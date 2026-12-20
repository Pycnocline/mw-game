//! 玩家分片的读取与随世界批次预写。

use super::state::AuthorityState;
use crate::save_read::block_registry;
use anyhow::{anyhow, Context, Result};
use mw_player_store::{LocalPlayers, PlayerError, PlayerState, PlayerStore};
use mw_save::DirStore;
use mw_session::PlayerId;

impl AuthorityState {
    /// 确保玩家已入场：读取已存分片，没有记录才新建。分片损坏则拒绝，不当作首次登录。
    ///
    /// 新玩家的初始位置优先取该票据可用的出生点，与在线位置的出生一致；取不到再用世界出生点。
    pub(super) fn ensure_player(
        &mut self,
        player: PlayerId,
        ticket: &[u8; 32],
        now_ms: u64,
    ) -> Result<()> {
        self.ensure_player_with(player, now_ms, |st| {
            match super::spawn::find_spawn(st, ticket) {
                Ok(p) => [f64::from(p.x) + 0.5, f64::from(p.y), f64::from(p.z) + 0.5],
                Err(_) => st.world_spawn(),
            }
        })
    }

    /// 崩溃重放时没有票据：新玩家用世界出生点（正常情况下日志里的入场记录已先给出出生点）。
    pub(super) fn ensure_player_replay(&mut self, player: PlayerId, now_ms: u64) -> Result<()> {
        if self.players.is_present(player) {
            return Ok(());
        }
        let stored = self.load_player_shard(player)?;
        let spawn = self.world_spawn();
        self.admit_player(player, stored, spawn, now_ms);
        Ok(())
    }

    /// 玩家入场：玩家表、体征表与饮食表一起，缺失按新玩家默认。已在场则不变。
    pub(super) fn admit_player(
        &mut self,
        player: PlayerId,
        stored: Option<PlayerState>,
        spawn: [f64; 3],
        now_ms: u64,
    ) {
        self.players.admit(player, stored, spawn, now_ms);
        self.vitals.admit(player.0, now_ms);
        self.diets.admit(player.0);
    }

    pub(super) fn world_spawn(&self) -> [f64; 3] {
        self.spawn.map_or([0.5, 80.0, 0.5], |p| {
            [p[0] as f64 + 0.5, p[1] as f64, p[2] as f64 + 0.5]
        })
    }

    /// 读已存分片；没有记录返回 `None`，分片损坏则报错，不当作首次登录。
    pub(super) fn load_player_shard(&mut self, player: PlayerId) -> Result<Option<PlayerState>> {
        let names = self.block_names.iter().skip(1).map(String::as_str);
        let reg = block_registry(std::iter::once("base:air").chain(names))?;
        let mut store = DirStore::open_readonly(&self.save_dir, &reg)?;
        match LocalPlayers::open(&mut store, self.players.registry()) {
            Ok(local) => local
                .load(player)
                .map_err(|e| anyhow!("player shard unavailable: {e}")),
            // 旧布局没有代文件，无法保存玩家分片，只能按新玩家处理。
            Err(PlayerError::WrongBatch) => Ok(None),
            Err(e) => Err(anyhow!("player index unavailable: {e}")),
        }
    }

    fn ensure_player_with(
        &mut self,
        player: PlayerId,
        now_ms: u64,
        spawn_of: impl FnOnce(&mut Self) -> [f64; 3],
    ) -> Result<()> {
        if self.players.is_present(player) {
            return Ok(());
        }
        let stored = self.load_player_shard(player)?;
        let spawn = spawn_of(self);
        if stored.is_none() {
            // 新玩家的出生点先进日志：崩溃时还没存档，重放才能还原同一个位置。
            self.log_admit(player, now_ms, spawn)?;
        }
        self.admit_player(player, stored, spawn, now_ms);
        Ok(())
    }
}

/// 在世界批次内预写脏玩家。返回已预写的快照，批次提交成功后登记为已存。
pub(super) fn stage_players(
    st: &AuthorityState,
    store: &mut DirStore,
) -> Result<Vec<(mw_player_store::PlayerState, u64)>> {
    let dirty = st.players.dirty();
    if dirty.is_empty() {
        return Ok(dirty);
    }
    let Some(base) = store.generation() else {
        // 旧布局：无处可存。保持脏集，等升级为代文件布局。
        return Ok(Vec::new());
    };
    let changes: Vec<_> = dirty.iter().map(|(s, _)| s.clone()).collect();
    LocalPlayers::open(store, st.players.registry())
        .and_then(|local| local.stage(base, &changes))
        .context("player shard stage")?;
    Ok(dirty)
}
