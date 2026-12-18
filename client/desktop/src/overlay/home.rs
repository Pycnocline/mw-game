//! 桌面打开或设置家时只装入领地域，保留其他模块的调度与命令回执。这里不推进游戏时间。
use mw_map::Waypoints;
use mw_mod_claims::{sync_local_home, ClaimsModule, CLAIMS_ID};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::DirStore;
use mw_world::{BlockPos, Registry};
use std::path::Path;

fn update(
    path: &Path,
    legacy: &str,
    requested: Option<BlockPos>,
) -> Result<Option<[i32; 3]>, String> {
    let mut store = DirStore::open(path, &Registry::new()).map_err(|e| e.to_string())?;
    let mut claims = ModuleSet::new()
        .add(ClaimsModule)
        .build(WorldConfig {
            seed: store.meta().seed as u64,
            ..Default::default()
        })
        .map_err(|e| format!("领地域初始化失败，{e:?}"))?;
    claims
        .load(&mut store)
        .map_err(|e| format!("领地域读档失败，{e:?}"))?;
    let before = claims.revision(CLAIMS_ID);
    let home = sync_local_home(&mut claims, legacy, requested)?;
    if claims.revision(CLAIMS_ID) != before {
        claims
            .save(&mut store)
            .map_err(|e| format!("领地域写档失败，{e:?}"))?;
    }
    Ok(home.map(|p| [p.x, p.y, p.z]))
}

pub(super) fn load(path: Option<&Path>) -> Result<Waypoints, String> {
    let Some(path) = path else {
        return Ok(Waypoints::default());
    };
    let text = match std::fs::read_to_string(path.join("waypoints.txt")) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    let mut points = Waypoints::from_text(&text);
    points.home = update(path, &text, None)?;
    Ok(points)
}

pub(super) fn set(path: Option<&Path>, [x, y, z]: [i32; 3]) -> Result<(), String> {
    if let Some(path) = path {
        update(path, "", Some(BlockPos::new(x, y, z)))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_mod_claims::ClaimsSnapshot;
    use mw_runtime::RawCmd;
    use mw_save::WorldMeta;

    #[test]
    fn desktop_shares_claims_with_headless_without_replaying_time_or_erasing_receipts() {
        let path = std::env::temp_dir().join(format!("mw-game-home-{}", std::process::id()));
        let mut store = DirStore::create(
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
        let overlay = super::super::Overlay::new(Some(path.clone()));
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
        assert_eq!(load(Some(&path)).unwrap().home, Some([10, 50, -1]));
        set(Some(&path), [20, 40, 60]).unwrap();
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
