//! 个人回家点单一来源入口（#1050）：
//! - 启用 `claims` 特性时，个人回家点唯一由 `mw-mod-claims` 领地域维护；旧 `waypoints.txt`
//!   里的 `home` 行仅在尚无个人家时一次性导入，之后不再覆盖，且绝不改动 `WorldMeta::spawn`。
//! - 关闭 `claims` 特性时，退回读写 `waypoints.txt` 的 `mw-map::Waypoints::home`。
use mw_map::Waypoints;
#[cfg(feature = "claims")]
use mw_ui::i18n::tr_args;
use std::path::Path;

#[cfg(feature = "claims")]
pub(super) fn update_with_store(
    store: &mut mw_save::DirStore,
    legacy: &str,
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
    let home = sync_local_home(&mut claims, legacy, requested)?;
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

pub(super) fn read_waypoints(path: Option<&Path>) -> Result<(Waypoints, String), String> {
    read_waypoints_in(path, &mw_play::main_dimension_slug())
}

/// 读某个维度的路标文件，主维度是 `waypoints.txt`，其余是 `waypoints.<slug>.txt`。
pub(super) fn read_waypoints_in(
    path: Option<&Path>,
    slug: &str,
) -> Result<(Waypoints, String), String> {
    let Some(path) = path else {
        return Ok((Waypoints::default(), String::new()));
    };
    let name = super::persist::sidecar(slug, "waypoints", "txt");
    let text = match std::fs::read_to_string(path.join(name)) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    Ok((Waypoints::from_text(&text), text))
}

#[cfg(all(test, feature = "claims"))]
pub(super) fn load_with_store(
    path: Option<&Path>,
    store: &mut mw_save::DirStore,
) -> Result<Waypoints, String> {
    let (mut points, text) = read_waypoints(path)?;
    points.home = update_with_store(store, &text, None)?;
    Ok(points)
}

#[cfg(not(feature = "claims"))]
pub(super) fn load_with_game(
    path: Option<&Path>,
    _game: &mut mw_play::VoxelGame,
) -> Result<Waypoints, String> {
    Ok(read_waypoints(path)?.0)
}

#[cfg(feature = "claims")]
pub(super) fn load_with_game(
    path: Option<&Path>,
    game: &mut mw_play::VoxelGame,
) -> Result<Waypoints, String> {
    let (mut points, text) = read_waypoints(path)?;
    if let Some(res) = game.with_save_store(|store| update_with_store(store, &text, None)) {
        points.home = res?;
    }
    Ok(points)
}

/// 记下当前维度的个人家。领地域只有主维度一份，其余维度的家随该维度的路标文件。
pub(super) fn set_with_game(
    path: Option<&Path>,
    slug: &str,
    game: &mut mw_play::VoxelGame,
    [x, y, z]: [i32; 3],
) -> Result<(), String> {
    if !super::persist::is_main(slug) {
        if let Some(path) = path {
            let mut points = read_waypoints_in(Some(path), slug)?.0;
            points.home = Some([x, y, z]);
            let name = super::persist::sidecar(slug, "waypoints", "txt");
            std::fs::write(path.join(name), points.to_text()).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    #[cfg(feature = "claims")]
    {
        let _ = path;
        if let Some(res) = game.with_save_store(|store| {
            update_with_store(store, "", Some(mw_world::BlockPos::new(x, y, z)))
        }) {
            res?;
        }
    }
    #[cfg(not(feature = "claims"))]
    if let Some(path) = path {
        let _ = game;
        let mut points = read_waypoints(Some(path))?.0;
        points.home = Some([x, y, z]);
        std::fs::write(path.join("waypoints.txt"), points.to_text()).map_err(|e| e.to_string())?;
    }
    Ok(())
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
        let file = path.join("waypoints.txt");
        std::fs::write(&file, "home 10 50 -1\nwp 工场\t32 12 62\n").unwrap();
        let mut overlay = super::super::Overlay::new(Some(path.clone()));
        let points = load_with_store(Some(&path), &mut store).unwrap();
        overlay.waypoints = points;
        overlay.waypoints_ready = true;
        assert_eq!(overlay.waypoints.home, Some([10, 50, -1]));
        overlay.save_waypoints();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "wp 工场\t32 12 62\n"
        );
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
        std::fs::write(&file, "home 5 5 5\nwp 工场\t32 12 62\n").unwrap();
        assert_eq!(
            load_with_store(Some(&path), &mut store).unwrap().home,
            Some([10, 50, -1])
        );
        let gen_before = store.generation().unwrap();
        update_with_store(&mut store, "", Some(BlockPos::new(20, 40, 60))).unwrap();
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
