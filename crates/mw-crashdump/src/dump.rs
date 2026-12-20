//! 转储入口：检查开关、淘汰旧文件、按平台写文件。

use crate::config::{dump_file_name, DumpConfig};
use crate::rotate::prune;
use std::io;
use std::path::PathBuf;

/// 写一份转储到 `cfg.dir/crash-<stamp>.dmp`；未开启时返回 `Ok(None)`。
///
/// 写入前会先按 `cfg.max_files - 1` 与总字节上限淘汰旧转储，给新文件留位置。
/// 失败时删除残缺文件并返回错误；宿主应只记录错误，不能让它影响原有崩溃处理。
pub fn write_dump(cfg: &DumpConfig, stamp: u64) -> io::Result<Option<PathBuf>> {
    if !cfg.enabled {
        return Ok(None);
    }
    std::fs::create_dir_all(&cfg.dir)?;
    let _ = prune(
        &cfg.dir,
        cfg.max_files.saturating_sub(1),
        cfg.max_total_bytes,
    );
    let path = cfg.dir.join(dump_file_name(stamp));
    match write_platform(&path) {
        Ok(()) => Ok(Some(path)),
        Err(err) => {
            let _ = std::fs::remove_file(&path);
            Err(err)
        }
    }
}

/// Linux 宿主需在 `main` 最前面调用：若本进程是转储辅助副本，则完成转储并退出进程。
///
/// 其他平台与普通启动下什么也不做。必须早于任何初始化，避免辅助副本打开窗口或日志。
pub fn run_helper_if_requested() {
    #[cfg(target_os = "linux")]
    crate::os_linux::run_helper_if_requested();
}

#[cfg(target_os = "linux")]
fn write_platform(path: &std::path::Path) -> io::Result<()> {
    crate::os_linux::dump_self(path)
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn write_platform(path: &std::path::Path) -> io::Result<()> {
    crate::os_local::dump_self(path)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn write_platform(_path: &std::path::Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "当前平台不支持内存转储",
    ))
}
