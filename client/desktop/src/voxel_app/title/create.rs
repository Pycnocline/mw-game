//! 把新建页的选择翻译成要开的世界。

use super::super::shell::{seed_from_input, Launch};
use crate::storage;
use mw_play::WorldProfile;
use mw_ui::{PackSelection, WorldProfileKind};

/// 种子超出范围时返回 `None`。
pub(super) fn launch(
    seed_text: &str,
    profile: WorldProfileKind,
    flat: bool,
    packs: PackSelection,
) -> Option<Launch> {
    let seed = seed_from_input(seed_text)?;
    let preset = preset(profile, flat);
    let profile = match profile {
        WorldProfileKind::Test => WorldProfile::test(),
        WorldProfileKind::Stable | WorldProfileKind::Expedition => WorldProfile::stable(),
    };
    Some(Launch::Local {
        dir: storage::new_world_dir(),
        seed,
        profile,
        packs: Some(packs),
        is_new: true,
        preset,
    })
}

fn preset(profile: WorldProfileKind, flat: bool) -> Option<&'static str> {
    // 固定地图随工厂内容编译，纯底座构建里没有这个预设。
    #[cfg(feature = "factory")]
    if profile == WorldProfileKind::Expedition {
        return Some(mw_play::EXPEDITION_PRESET);
    }
    (flat && profile != WorldProfileKind::Expedition).then_some(mw_play::FLAT_PRESET)
}
