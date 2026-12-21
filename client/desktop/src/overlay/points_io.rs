//! 路标域在存档里的读写：单机只有一名玩家（记为 1），域名与字节同服务端。
//!
//! 个人家的主维度在启用 `claims` 时归领地域（见 `home`），其余全在路标域里。
//! 改动先记在 [`mw_mod_waypoints::PlayerView`] 里，随存档由 [`Overlay::flush_waypoints`] 单独提交一代。

use super::Overlay;
use mw_mod_waypoints::STATE_DOMAIN;
use mw_play::VoxelGame;
use mw_save::StateStore;
use mw_ui::i18n::tr_args;

/// 单机唯一玩家在路标域里的编号。
pub(super) const SOLO: u64 = 1;

impl Overlay {
    /// 读出路标域；启用 `claims` 时再从领地域取主维度的家。
    pub(super) fn load_points(&mut self, game: &mut VoxelGame) -> Result<(), String> {
        let bytes = game
            .with_save_store(|s| s.read_state(STATE_DOMAIN).map_err(|e| e.to_string()))
            .transpose()?
            .flatten();
        self.waypoints.load(bytes.as_deref())?;
        #[cfg(feature = "claims")]
        self.waypoints
            .set_main_home(super::home::claims_home(game)?);
        Ok(())
    }

    /// 路标有改动时单独提交成一代（与个人家同一做法），失败返回提示并保留未写出标记。
    /// 没有世界目录或路标域没读好时不写，免得覆盖没读出来的旧档。
    pub fn flush_waypoints(&mut self, game: &mut VoxelGame) -> Option<String> {
        if !self.waypoints_ready || self.world.is_none() {
            return None;
        }
        let bytes = self.waypoints.take_save()?;
        let saved = game.with_save_store(|store| {
            store.begin_batch();
            let saved = store
                .write_state(STATE_DOMAIN, &bytes)
                .map_err(|e| e.to_string())
                .and_then(|()| store.commit_batch().map_err(|e| e.to_string()));
            if saved.is_err() {
                store.abort_batch();
            }
            saved
        });
        let Some(Err(err)) = saved else {
            return None;
        };
        self.waypoints.mark_dirty();
        let msg = tr_args(
            "desk.persist.waypoints_write",
            &[("path", STATE_DOMAIN), ("err", &err)],
        );
        eprintln!("{msg}");
        Some(msg)
    }
}
