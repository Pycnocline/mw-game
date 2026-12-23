//! 哪些世界归本地宿主。旧单机和它各存一份玩家数据，同一个世界不能轮流用两边打开，
//! 所以在世界元数据里记一笔，记过的只由本地宿主打开。

use std::path::Path;

const RECORD: &str = "local_host";

/// 这个世界是否归本地宿主。读不出元数据时算不是。
pub fn is_hosted(dir: &Path) -> bool {
    mw_save::read_world_meta(dir).is_ok_and(|m| m.records.contains_key(RECORD))
}

/// 把一个刚建好的世界或存档副本交给本地宿主。世界必须没有打开。
pub fn mark_hosted(dir: &Path) -> Result<(), String> {
    mw_save::manage::set_record(dir, RECORD, "1").map_err(|e| e.to_string())
}
