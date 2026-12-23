//! 世界的作弊开关：世界目录下的 `cheats.txt`，内容是 `on` 或 `off`，没有就算关。
//!
//! 旧单机和本地宿主用同一个文件，存档副本会带上它。

use mw_network::authority::AuthorityGrants;
use std::path::{Path, PathBuf};

const FILE: &str = "cheats.txt";

/// 读作弊开关。
pub fn load_cheats(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join(FILE)).is_ok_and(|t| t.trim() == "on")
}

/// 写作弊开关。
pub fn save_cheats(dir: &Path, on: bool) -> std::io::Result<()> {
    std::fs::write(dir.join(FILE), if on { "on" } else { "off" })
}

/// 盯着服务端的开关：`/cheats` 只改服务端内存，变了由这里写回世界目录。
pub(crate) struct Switch {
    grants: AuthorityGrants,
    dir: PathBuf,
    saved: bool,
}

impl Switch {
    pub(crate) fn new(grants: AuthorityGrants, dir: PathBuf, saved: bool) -> Self {
        Self { grants, dir, saved }
    }

    /// 和上次写的不同就写。写不成只报一次，下次再变时重写。
    pub(crate) fn note(&mut self) -> std::io::Result<()> {
        match self.grants.host() {
            Some((_, on)) if on != self.saved => {
                self.saved = on;
                save_cheats(&self.dir, on)
            }
            _ => Ok(()),
        }
    }
}
