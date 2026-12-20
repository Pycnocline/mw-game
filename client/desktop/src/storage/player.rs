//! 旧版 `player.json` 损坏时的原件隔离保留。玩家状态本身由宿主持有，见 `mw_play::PlayerHost`。

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// 选择不会覆盖已有备份的隔离路径：`player.json.corrupt`、`player.json.1.corrupt`……
fn next_corrupt_path(dir: &Path) -> PathBuf {
    let first = dir.join("player.json.corrupt");
    if !first.exists() {
        return first;
    }
    (1u64..)
        .map(|n| dir.join(format!("player.json.{n}.corrupt")))
        .find(|p| !p.exists())
        .expect("unbounded backup index")
}

/// 将损坏的 `player.json` 改名保留为不覆写旧备份的 `.corrupt` 文件，返回新路径。
fn preserve_corrupt_player(world: &Path) -> io::Result<PathBuf> {
    let src = world.join("player.json");
    let dst = next_corrupt_path(world);
    fs::rename(&src, &dst)?;
    Ok(dst)
}

/// 旧版 `player.json` 损坏时，把原件隔离保留为 `player.json.corrupt`（重名时递增编号），
/// 绝不让后续保存覆写原件，返回一条可直接推送进 HUD 的本地化告警。
/// 隔离失败时拒绝开局。
pub fn quarantine_corrupt_player(world: &Path, err: &str) -> Result<String, String> {
    handle_corrupt(world, err)
}

fn handle_corrupt(dir: &Path, err: &str) -> Result<String, String> {
    match preserve_corrupt_player(dir) {
        Ok(backup) => {
            let name = backup
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("player.json.corrupt")
                .to_owned();
            Ok(mw_ui::i18n::tr_args(
                "desk.storage.player_corrupt_kept",
                &[("backup", &name), ("error", err)],
            ))
        }
        Err(backup_err) => Err(mw_ui::i18n::tr_args(
            "desk.storage.player_corrupt_keep_failed",
            &[("backup_err", &backup_err.to_string()), ("error", err)],
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(name: &str) -> PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "mw-player-store-{name}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn corrupt_originals_are_kept_with_increasing_numbers() {
        let dir = temp_dir("corrupt");
        let raw = b"{broken-player-json";
        fs::write(dir.join("player.json"), raw).unwrap();
        let warn = quarantine_corrupt_player(&dir, "bad json").unwrap();
        assert!(warn.contains("player.json.corrupt"), "{warn}");
        assert!(!dir.join("player.json").exists());
        assert_eq!(fs::read(dir.join("player.json.corrupt")).unwrap(), raw);

        let raw2 = b"{second-corrupt";
        fs::write(dir.join("player.json"), raw2).unwrap();
        let warn2 = quarantine_corrupt_player(&dir, "bad json 2").unwrap();
        assert!(warn2.contains("player.json.1.corrupt"), "{warn2}");
        assert_eq!(fs::read(dir.join("player.json.corrupt")).unwrap(), raw);
        assert_eq!(fs::read(dir.join("player.json.1.corrupt")).unwrap(), raw2);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_quarantine_refuses_and_leaves_the_path_alone() {
        let dir = temp_dir("keep-failed");
        // 原件不存在，改名失败，必须拒开而不是静默继续。
        assert!(quarantine_corrupt_player(&dir, "x").is_err());
        assert!(!dir.join("player.json.corrupt").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
