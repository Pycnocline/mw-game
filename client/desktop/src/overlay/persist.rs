//! 作弊开关的存取：世界目录下的侧车文件。没有世界目录时不存。
//!
//! 地图文件见 `map_store`。个人路标在存档的路标域（见 `points_io`），各维度的路标按维度标识分开。

use std::path::Path;

/// `slug` 是否主维度的 `FileSlug`。
pub(super) fn is_main(slug: &str) -> bool {
    slug == mw_play::main_dimension_slug()
}

/// 作弊开关，存在世界目录的 `cheats.txt`。
pub fn load_cheats(world: Option<&Path>) -> bool {
    world
        .and_then(|w| std::fs::read_to_string(w.join("cheats.txt")).ok())
        .is_some_and(|t| t.trim() == "on")
}

pub fn save_cheats(world: Option<&Path>, on: bool) {
    if let Some(w) = world {
        let _ = std::fs::write(w.join("cheats.txt"), if on { "on" } else { "off" });
    }
}

/// 旧档首行的个人重生点由 mw-play 开档时处理，桌面端只还原后面的体征。
fn legacy_body(text: &str) -> Option<&str> {
    let (head, rest) = text.split_once('\n').unwrap_or((text, ""));
    (head.split_whitespace().next() == Some("respawn")).then_some(rest)
}

/// 从开档读到的玩家记录还原体征和饮食。记录由宿主随世界同代保存，不再读写旧侧车文件。
pub fn load_vitals(game: &mut mw_play::VoxelGame) {
    let record = game.player_record().record.clone();
    if let Some(text) = &record.vitals {
        game.restore_vitals(legacy_body(text).unwrap_or(text));
    }
    if let Some(text) = &record.diet {
        game.restore_hunger(text);
    }
}
