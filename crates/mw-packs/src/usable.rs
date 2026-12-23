//! 玩法包方块收尾：有窗口的方块一律可右键使用。
//!
//! 分片里的方块是按占位整格方块登记的，默认不可使用；单机只对可使用的方块处理右键，
//! 不补这一步，控制器和料口即使有窗口也打不开。

use mw_world::Registry;
use std::collections::BTreeSet;

pub(crate) fn mark_windows(registry: &mut Registry) -> Result<(), String> {
    let machines: BTreeSet<String> = mw_content::shell_window_blocks()
        .map_err(|e| e.0)?
        .into_iter()
        .collect();
    registry.mark_usable(|name| machines.contains(name) || crate::has_site_page(name));
    Ok(())
}
