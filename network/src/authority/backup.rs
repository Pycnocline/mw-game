//! 运行中备份：在模拟线程的安全边界存档、同步日志，再把整个世界拷进 `backups/`。
//!
//! 模拟线程是世界目录唯一的写者，拷贝期间它停在这里，世界代、玩家分片（含数据库）和
//! 交接日志因此互相对得上。备份目录本身就是一个可直接开服的世界。

use super::state::AuthorityState;
use anyhow::{Context, Result};
use std::path::Path;

pub(super) fn run(st: &mut AuthorityState, dir: &Path, stamp: u64, keep: usize) -> Result<String> {
    super::boundary::save_boundary(st, dir)?;
    if let Some(log) = &mut st.handoff {
        log.sync()?;
    }
    mw_save::backup::create_backup(dir, stamp, keep).context("world backup")
}
