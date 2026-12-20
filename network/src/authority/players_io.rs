//! 玩家分片的读取与随世界批次预写。

use super::state::AuthorityState;
use crate::save_read::block_registry;
use anyhow::{anyhow, Context, Result};
use mw_player_store::{LocalPlayers, PlayerError, PlayerStore};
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
        if self.players.is_present(player) {
            return Ok(());
        }
        let names = self.block_names.iter().skip(1).map(String::as_str);
        let reg = block_registry(std::iter::once("base:air").chain(names))?;
        let mut store = DirStore::open_readonly(&self.save_dir, &reg)?;
        let stored = match LocalPlayers::open(&mut store, self.players.registry()) {
            Ok(local) => local
                .load(player)
                .map_err(|e| anyhow!("player shard unavailable: {e}"))?,
            // 旧布局没有代文件，无法保存玩家分片，只能按新玩家处理。
            Err(PlayerError::WrongBatch) => None,
            Err(e) => return Err(anyhow!("player index unavailable: {e}")),
        };
        let spawn = match super::spawn::find_spawn(self, ticket) {
            Ok(p) => [f64::from(p.x) + 0.5, f64::from(p.y), f64::from(p.z) + 0.5],
            Err(_) => self.spawn.map_or([0.5, 80.0, 0.5], |p| {
                [p[0] as f64 + 0.5, p[1] as f64, p[2] as f64 + 0.5]
            }),
        };
        self.players.admit(player, stored, spawn, now_ms);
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
