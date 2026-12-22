//! 玩家分片的读取与随世界批次预写。后端由世界自己声明：绑定了玩家数据库就用它，否则用文件分片。

use super::state::AuthorityState;
use crate::save_read::block_registry;
use anyhow::{anyhow, ensure, Context, Result};
use mw_items::ItemRegistry;
use mw_player_store::{LocalPlayers, PlayerError, PlayerState, PlayerStore, BACKEND_DOMAIN};
use mw_save::{ChunkStore, DirStore, StateStore};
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
        match load_saved_player(&mut store, self.players.registry(), player) {
            Ok(state) => Ok(state),
            // 旧布局没有代文件，无法保存玩家分片，只能按新玩家处理。
            Err(PlayerError::WrongBatch) => Ok(None),
            Err(e) => Err(anyhow!("player shard unavailable: {e}")),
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
    stage_saved_player(store, st.players.registry(), base, &changes)
        .context("player shard stage")?;
    Ok(dirty)
}

fn bound(store: &mut DirStore) -> Result<bool, PlayerError> {
    Ok(store.read_state(BACKEND_DOMAIN)?.is_some())
}

/// 读盘上的玩家快照，按世界绑定的后端取（运维与核对用）。没存过返回 `None`。
pub fn load_saved_player(
    store: &mut DirStore,
    items: &ItemRegistry,
    player: PlayerId,
) -> Result<Option<PlayerState>, PlayerError> {
    if bound(store)? {
        database::load(store, items, player)
    } else {
        LocalPlayers::open(store, items)?.load(player)
    }
}

/// 把玩家快照预写进当前批次，按世界绑定的后端写；`base` 是批次开始时的代号。
pub fn stage_saved_player(
    store: &mut DirStore,
    items: &ItemRegistry,
    base: u64,
    changes: &[PlayerState],
) -> Result<(), PlayerError> {
    if bound(store)? {
        database::stage(store, items, base, changes)
    } else {
        LocalPlayers::open(store, items)?.stage(base, changes)
    }
}

#[cfg(feature = "player-db")]
mod database {
    use super::*;
    use mw_player_db::PlayerDb;
    use mw_player_store::BlobPlayers;

    pub(super) fn load(
        store: &mut DirStore,
        items: &ItemRegistry,
        player: PlayerId,
    ) -> Result<Option<PlayerState>, PlayerError> {
        let mut db = PlayerDb::open(store)?;
        BlobPlayers::open(store, items, &mut db)?.load(player)
    }

    pub(super) fn stage(
        store: &mut DirStore,
        items: &ItemRegistry,
        base: u64,
        changes: &[PlayerState],
    ) -> Result<(), PlayerError> {
        let mut db = PlayerDb::open(store)?;
        BlobPlayers::open(store, items, &mut db)?.stage(base, changes)
    }

    pub(super) fn bind(store: &mut DirStore) -> Result<(), PlayerError> {
        PlayerDb::open(store).map(drop)
    }
}

/// 不带数据库后端的构建：绑定了数据库的世界一律拒绝，不能退回文件分片另写一份。
#[cfg(not(feature = "player-db"))]
mod database {
    use super::*;

    fn missing() -> PlayerError {
        PlayerError::Invalid("本构建不带玩家数据库".into())
    }

    pub(super) fn load(
        _: &mut DirStore,
        _: &ItemRegistry,
        _: PlayerId,
    ) -> Result<Option<PlayerState>, PlayerError> {
        Err(missing())
    }

    pub(super) fn stage(
        _: &mut DirStore,
        _: &ItemRegistry,
        _: u64,
        _: &[PlayerState],
    ) -> Result<(), PlayerError> {
        Err(missing())
    }

    pub(super) fn bind(_: &mut DirStore) -> Result<(), PlayerError> {
        Err(missing())
    }
}

/// 让一个还没有玩家分片的世界改用本地数据库保存玩家。停服时执行；已经绑定则只核对。
pub fn enable_player_db(dir: &std::path::Path) -> Result<()> {
    let save =
        crate::save_read::load_consistent_save(dir, &Default::default(), &Default::default())?;
    let mut store = DirStore::open(dir, &save.blocks)?;
    ensure!(
        store.generation().is_some(),
        "旧布局的世界不能绑定玩家数据库"
    );
    store.begin_batch();
    database::bind(&mut store)?;
    store.flush()?;
    Ok(())
}

/// 新世界默认用本地数据库：代文件布局、还没绑定、也没写过任何玩家分片时绑定。
/// 已经在用文件分片的世界保持原样。
#[cfg(feature = "player-db")]
pub(super) fn adopt_player_db(dir: &std::path::Path) -> Result<()> {
    let save =
        crate::save_read::load_consistent_save(dir, &Default::default(), &Default::default())?;
    let mut store = DirStore::open(dir, &save.blocks)?;
    if store.generation().is_none() || bound(&mut store)? {
        return Ok(());
    }
    if store.read_state(mw_player_store::INDEX_DOMAIN)?.is_some() {
        return Ok(());
    }
    store.begin_batch();
    database::bind(&mut store)?;
    store.flush()?;
    Ok(())
}

/// 不带数据库后端的构建照旧用文件分片。
#[cfg(not(feature = "player-db"))]
pub(super) fn adopt_player_db(_: &std::path::Path) -> Result<()> {
    Ok(())
}
