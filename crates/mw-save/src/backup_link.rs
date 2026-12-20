//! 备份用的硬链接与后台创建。
//!
//! 代文件布局下文件名带代号、从不原地改写，旧布局文件也是写临时文件再改名，所以备份可以
//! 直接硬链接已落盘的文件，不拷贝字节；链接失败（跨卷、不支持硬链接）时退回同步拷贝。

use crate::backup::create_backup;
use crate::error::SaveError;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};

fn copy_file_synced(src: &Path, dst: &Path) -> Result<(), SaveError> {
    let mut reader = fs::File::open(src)?;
    let mut writer = fs::File::create(dst)?;
    io::copy(&mut reader, &mut writer)?;
    writer.sync_all()?;
    Ok(())
}

/// `link` 为真且文件是不可变的受管文件时硬链接；侧车文件可能被原地改写，一律拷贝。
pub(crate) fn place(src: &Path, dst: &Path, link: bool) -> Result<(), SaveError> {
    if link {
        link_or_copy(src, dst)
    } else {
        copy_file_synced(src, dst)
    }
}

/// 硬链接优先，失败自动退回带 fsync 的拷贝。
fn link_or_copy(src: &Path, dst: &Path) -> Result<(), SaveError> {
    match fs::hard_link(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            let _ = fs::remove_file(dst);
            copy_file_synced(src, dst)
        }
    }
}

/// 在后台线程创建常规备份，退出流程不必等待；返回线程句柄，`join` 得到备份目录名或错误。
/// 调用前存档须已落盘（先 `barrier`），备份只引用当前已提交的一代。
pub fn create_backup_background(
    world_dir: impl Into<PathBuf>,
    stamp: u64,
    keep_last: usize,
) -> JoinHandle<Result<String, SaveError>> {
    let dir = world_dir.into();
    thread::Builder::new()
        .name("mw-save-backup".into())
        .spawn(move || create_backup(&dir, stamp, keep_last))
        .expect("启动备份线程")
}
