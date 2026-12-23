//! `//export`、`//import`：长方体清单文件放在存档目录的 `exports/` 下。

use super::Overlay;
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};
use std::path::PathBuf;

fn path_of(name: &str) -> Result<PathBuf, String> {
    Ok(crate::storage::directory()?
        .join("exports")
        .join(format!("{name}.txt")))
}

fn export(game: &mut VoxelGame, name: &str) -> Result<String, String> {
    let (a, b) = game
        .sculpt_outline()
        .ok_or_else(|| tr("play.build.need_corners"))?;
    let text = game.export_boxlist(a, b)?;
    let path = path_of(name)?;
    let shown = path.display().to_string();
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&path, text))
        .map_err(|e| {
            tr_args(
                "desk.boxlist.write_failed",
                &[("path", &shown), ("err", &e.to_string())],
            )
        })?;
    Ok(tr_args("desk.boxlist.exported", &[("path", &shown)]))
}

fn import(game: &mut VoxelGame, name: &str) -> Result<String, String> {
    let path = path_of(name)?;
    let text = std::fs::read_to_string(&path).map_err(|e| {
        tr_args(
            "desk.boxlist.read_failed",
            &[
                ("path", &path.display().to_string()),
                ("err", &e.to_string()),
            ],
        )
    })?;
    game.import_boxlist(&text)
}

impl Overlay {
    pub(crate) fn boxlist_command(&mut self, load: bool, name: &str, game: &mut VoxelGame) {
        let done = if load {
            import(game, name)
        } else {
            export(game, name)
        };
        match done {
            Ok(text) => self.say_ok(text),
            Err(why) => self.say_fail(why),
        }
    }
}
