//! 个人回家点单一来源入口（#1050）：
//! - 启用 `claims` 特性时，主维度的个人家唯一由 `mw-mod-claims` 领地域维护，且绝不改动 `WorldMeta::spawn`；
//!   其余维度的家在路标域。
//! - 关闭 `claims` 特性时，各维度的家都在路标域（`mw-mod-waypoints` 的 `home`）。
#[cfg(feature = "claims")]
use mw_ui::i18n::tr_args;

#[cfg(feature = "claims")]
pub(super) fn update_with_store(
    store: &mut mw_save::DirStore,
    requested: Option<mw_world::BlockPos>,
) -> Result<Option<[i32; 3]>, String> {
    use mw_mod_claims::{sync_local_home, ClaimsModule, CLAIMS_ID};
    use mw_runtime::{ModuleSet, WorldConfig};
    let mut claims = ModuleSet::new()
        .add(ClaimsModule)
        .build(WorldConfig {
            seed: store.meta().seed as u64,
            ..Default::default()
        })
        .map_err(|e| tr_args("desk.home.init_fail", &[("err", &format!("{e:?}"))]))?;
    claims
        .load(store)
        .map_err(|e| tr_args("desk.home.load_fail", &[("err", &format!("{e:?}"))]))?;
    let before = claims.revision(CLAIMS_ID);
    let home = sync_local_home(&mut claims, "", requested)?;
    if claims.revision(CLAIMS_ID) != before {
        // 只提交 claims 相关的状态域成一代，避免 store.flush() 在非存档时刻把会话里的脏区块一并提交。
        store.begin_batch();
        let saved = claims
            .save(store)
            .map_err(|e| format!("{e:?}"))
            .and_then(|()| store.commit_batch().map_err(|e| e.to_string()));
        if let Err(err) = saved {
            store.abort_batch();
            return Err(tr_args("desk.home.save_fail", &[("err", &err)]));
        }
    }
    Ok(home.map(|p| [p.x, p.y, p.z]))
}

/// 领地域里主维度的个人家；没有世界存档时为空。
#[cfg(feature = "claims")]
pub(super) fn claims_home(game: &mut mw_play::VoxelGame) -> Result<Option<[i32; 3]>, String> {
    game.with_save_store(|store| update_with_store(store, None))
        .unwrap_or(Ok(None))
}

/// 把主维度的个人家记进领地域。
#[cfg(feature = "claims")]
pub(super) fn set_claims_home(
    game: &mut mw_play::VoxelGame,
    [x, y, z]: [i32; 3],
) -> Result<(), String> {
    let at = mw_world::BlockPos::new(x, y, z);
    if let Some(res) = game.with_save_store(|store| update_with_store(store, Some(at))) {
        res?;
    }
    Ok(())
}

impl super::Overlay {
    /// 记当前维度的个人家：主维度（启用 `claims` 时）写领地域，其余写路标域。
    pub(super) fn set_home(
        &mut self,
        game: &mut mw_play::VoxelGame,
        at: [i32; 3],
    ) -> Result<(), String> {
        #[cfg(feature = "claims")]
        if super::persist::is_main(&self.dim) {
            set_claims_home(game, at)?;
        }
        #[cfg(not(feature = "claims"))]
        let _ = game;
        self.waypoints.set_home(at)
    }
}

#[cfg(all(test, feature = "claims"))]
mod tests {
    use super::*;
    use mw_mod_claims::{ClaimsModule, ClaimsSnapshot, CLAIMS_ID};
    use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
    use mw_save::{DirStore, WorldMeta};
    use mw_world::{BlockPos, Registry};

    #[test]
    fn desktop_shares_claims_with_headless_without_replaying_time_or_erasing_receipts() {
        let path = std::env::temp_dir().join(format!("mw-game-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let mut store = DirStore::create_generational(
            &path,
            &Registry::new(),
            WorldMeta {
                seed: 17,
                spawn: Some([42, 83, -5]),
                ..Default::default()
            },
        )
        .unwrap();
        let first = update_with_store(&mut store, Some(BlockPos::new(10, 50, -1)));
        assert_eq!(first.unwrap(), Some([10, 50, -1]));
        let build = || {
            ModuleSet::new()
                .add(ClaimsModule)
                .build(WorldConfig {
                    seed: 17,
                    ..Default::default()
                })
                .unwrap()
        };
        let mut host = build();
        host.load(&mut store).unwrap();
        let cmd = RawCmd {
            target: CLAIMS_ID.into(),
            player: 2,
            op: 1,
            expected_revision: 1,
            payload: b"home_set 9 18 27".to_vec(),
        };
        let receipt = host.submit(cmd.clone()).unwrap();
        host.advance(173).unwrap();
        host.save(&mut store).unwrap();
        assert_eq!(
            update_with_store(&mut store, None).unwrap(),
            Some([10, 50, -1])
        );
        let gen_before = store.generation().unwrap();
        update_with_store(&mut store, Some(BlockPos::new(20, 40, 60))).unwrap();
        assert_eq!(store.generation().unwrap(), gen_before + 1);
        let mut reopened = build();
        reopened.load(&mut store).unwrap();
        assert_eq!(reopened.now_ms(), 173);
        assert_eq!(reopened.submit(cmd).unwrap(), receipt);
        let claims = reopened.snapshot::<ClaimsSnapshot>().unwrap().1;
        assert_eq!(claims.homes[&1].0, BlockPos::new(20, 40, 60));
        assert_eq!(claims.homes[&2].0, BlockPos::new(9, 18, 27));
        assert_eq!(store.meta().spawn, Some([42, 83, -5]));
        std::fs::remove_dir_all(path).unwrap();
    }
}
