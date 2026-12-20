//! `/dim`：列出维度，或换到指定维度（不存在就创建）。
//!
//! 换维本身、落点与渲染缓存的清理都在 `mw-play`：宿主把旧实例的网格键并入下一帧的
//! `FrameOutput::removed`，渲染器按既有路径移除；小地图与路标由 `dimension.rs` 每帧跟随。

use super::Overlay;
use mw_play::VoxelGame;
use mw_ui::i18n::tr_args;

impl Overlay {
    pub(super) fn dim_command(&mut self, name: Option<String>, game: &mut VoxelGame) {
        let Some(name) = name else {
            let list: Vec<String> = game
                .known_dimensions()
                .iter()
                .map(|d| d.as_str().to_owned())
                .collect();
            return self.say_ok(tr_args(
                "desk.exec.dim_list",
                &[
                    ("list", &list.join(" ")),
                    ("now", game.active_dimension().as_str()),
                ],
            ));
        };
        match game.dim_command(&name) {
            Ok(a) => {
                let key = if a.created {
                    "desk.exec.dim_created"
                } else if a.stayed {
                    "desk.exec.dim_same"
                } else {
                    "desk.exec.dim_moved"
                };
                self.say_ok(tr_args(key, &[("id", a.dimension.as_str())]));
            }
            Err(e) => self.say_fail(tr_args("desk.exec.dim_fail", &[("err", &e)])),
        }
    }
}
