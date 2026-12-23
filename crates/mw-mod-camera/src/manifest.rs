//! `mw-mod-camera` 玩法包静态清单。探头是站点宿主托管的站点，不单独占玩法包注册表一项。

use super::{CAMERA_ID, SCREEN_ID};

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "camera",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["camera"],
    domains: &[CAMERA_ID, SCREEN_ID],
};
