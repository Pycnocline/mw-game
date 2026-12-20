//! 玩家背包与模式文件（`player.json`）的原子写入、读取与损坏原件隔离保留。

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn write_atomic_json(dir: &Path, name: &str, contents: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("{name}-{}.tmp", std::process::id()));
    let mut file = fs::File::create(&temp)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, dir.join(format!("{name}.json")))
}

/// 玩家物品和游戏模式，放在该世界的存档目录里。没有存档目录时不存。
pub fn save_voxel_player(world: Option<&Path>, text: &str) -> Result<(), String> {
    match world {
        Some(dir) => write_atomic_json(dir, "player", text)
            .map_err(|_| mw_ui::i18n::tr("desk.storage.save_inventory_failed")),
        None => Ok(()),
    }
}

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

/// 未安装物品的有效存档要留在原处，不能走损坏隔离或空背包存档流程。
#[derive(Debug)]
pub enum PlayerLoadError {
    /// 无法读取的内容。
    Corrupt(String),
    /// 当前物品表缺少的稳定物品键。
    MissingItem(String),
}

impl From<String> for PlayerLoadError {
    fn from(error: String) -> Self {
        Self::Corrupt(error)
    }
}

/// 读取并尝试通过 `restore` 恢复 `player.json`。
///
/// 若文件损坏（非法 UTF-8、非法 JSON 或结构校验失败），会先将原件隔离保留为
/// `player.json.corrupt`（重名时递增编号），绝不让后续自动存档覆写原件，
/// 并返回一条可直接推送进 HUD 通知队列的本地化告警。
/// 缺少物品或不能读取文件时拒绝开局，以免下次保存覆盖原件。
pub fn restore_voxel_player(
    world: Option<&Path>,
    restore: impl FnOnce(&str) -> Result<(), PlayerLoadError>,
) -> Result<Option<String>, String> {
    let Some(dir) = world else { return Ok(None) };
    let path = dir.join("player.json");
    match fs::read_to_string(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => handle_corrupt(dir, &e.to_string()),
        Err(e) => Err(mw_ui::i18n::tr_args(
            "desk.storage.player_read_failed",
            &[("error", &e.to_string())],
        )),
        Ok(text) => match restore(&text) {
            Ok(()) => Ok(None),
            Err(PlayerLoadError::Corrupt(e)) => handle_corrupt(dir, &e),
            Err(PlayerLoadError::MissingItem(key)) => Err(mw_ui::i18n::tr_args(
                "desk.storage.player_missing_item",
                &[("item", &key)],
            )),
        },
    }
}

fn handle_corrupt(dir: &Path, err: &str) -> Result<Option<String>, String> {
    match preserve_corrupt_player(dir) {
        Ok(backup) => {
            let name = backup
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("player.json.corrupt")
                .to_owned();
            Ok(Some(mw_ui::i18n::tr_args(
                "desk.storage.player_corrupt_kept",
                &[("backup", &name), ("error", err)],
            )))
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
    fn corrupt_player_json_is_preserved_and_not_overwritten_by_next_save() {
        let dir = temp_dir("corrupt");
        let raw = b"{broken-player-json";
        fs::write(dir.join("player.json"), raw).unwrap();

        let warn = restore_voxel_player(Some(&dir), |_| {
            Err(PlayerLoadError::Corrupt("bad json".into()))
        })
        .unwrap()
        .expect("should return visible warning");
        assert!(warn.contains("player.json.corrupt"), "{warn}");
        assert!(!dir.join("player.json").exists());
        assert_eq!(fs::read(dir.join("player.json.corrupt")).unwrap(), raw);

        // 下次保存写入新 player.json，不得覆写已保留的原件。
        save_voxel_player(Some(&dir), r#"{"version":1}"#).unwrap();
        assert_eq!(fs::read(dir.join("player.json.corrupt")).unwrap(), raw);
        assert_eq!(
            fs::read_to_string(dir.join("player.json")).unwrap(),
            r#"{"version":1}"#
        );

        // 再次损坏时应递增编号，同时保留两份坏原件。
        let raw2 = b"{second-corrupt";
        fs::write(dir.join("player.json"), raw2).unwrap();
        let warn2 = restore_voxel_player(Some(&dir), |_| {
            Err(PlayerLoadError::Corrupt("bad json 2".into()))
        })
        .unwrap()
        .expect("should return second warning");
        assert!(warn2.contains("player.json.1.corrupt"), "{warn2}");
        assert_eq!(fs::read(dir.join("player.json.corrupt")).unwrap(), raw);
        assert_eq!(fs::read(dir.join("player.json.1.corrupt")).unwrap(), raw2);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_read_stops_open_and_leaves_the_path_alone() {
        let dir = temp_dir("read-error");
        let path = dir.join("player.json");
        fs::create_dir(&path).unwrap();
        assert!(restore_voxel_player(Some(&dir), |_| Ok(())).is_err());
        assert!(path.is_dir());
        assert!(!dir.join("player.json.corrupt").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_utf8_player_json_is_preserved_and_missing_file_is_silent() {
        let dir = temp_dir("utf8");
        assert_eq!(restore_voxel_player(Some(&dir), |_| Ok(())).unwrap(), None);

        let raw = [0xffu8, 0xfe, 0xfd];
        fs::write(dir.join("player.json"), raw).unwrap();
        let warn = restore_voxel_player(Some(&dir), |_| Ok(()))
            .unwrap()
            .expect("should warn on bad utf8");
        assert!(warn.contains("player.json.corrupt"), "{warn}");
        assert_eq!(fs::read(dir.join("player.json.corrupt")).unwrap(), raw);

        let _ = fs::remove_dir_all(dir);
    }
}
