//! 同步与后台备份共用文件筛选。只有不可变受管文件可以硬链接。

use crate::backup::{
    is_real_file, is_temp_name, path_occupied, prune_regular_backups, BACKUPS_DIR,
};
use crate::error::SaveError;
use crate::generation::{DirIo, SaveIo};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, JoinHandle};

/// 一次列出顶层普通文件。排除临时文件、锁、子目录和符号链接。
pub(crate) fn files(src: &Path) -> Result<impl Iterator<Item = String>, SaveError> {
    let names = DirIo::open_readonly(src)?.list()?;
    Ok(names
        .into_iter()
        .filter(|name| name != BACKUPS_DIR && name != ".mw-lock" && !is_temp_name(name)))
}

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

// 链接不可用时，限制等候后台复制的打开文件数。超出部分在返回前流式复制。
const MAX_OPEN: usize = 32;
type Link = fn(&Path, &Path) -> io::Result<()>;

struct Frozen {
    temp: PathBuf,
    generational: bool,
    readers: Vec<(File, PathBuf)>,
    unsynced: Vec<PathBuf>,
}

impl Drop for Frozen {
    fn drop(&mut self) {
        // 耗尽描述符时，递归删除临时目录本身也要先能打开目录。
        self.readers.clear();
        if !self.temp.as_os_str().is_empty() {
            let _ = fs::remove_dir_all(&self.temp);
        }
    }
}

impl Frozen {
    fn capture(dir: &Path, name: &str, link: Link) -> Result<Self, SaveError> {
        let world = dir.join("world.txt");
        if !is_real_file(&world) {
            return Err(SaveError::Corrupt("缺少 world.txt，无法创建备份".into()));
        }
        let generational = crate::gens::is_stub(&fs::read_to_string(world)?);
        let backups = dir.join(BACKUPS_DIR);
        fs::create_dir_all(&backups)?;
        if path_occupied(&backups.join(name))? {
            return Err(SaveError::Corrupt(format!("备份已存在：{name}")));
        }
        // 私有目录不与同步备份的 b.<stamp>.tmp 共用，失败只能删除自己的文件。
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let temp = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = backups.join(format!(".tmp-{name}-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        };
        let mut job = Self {
            temp,
            generational,
            readers: Vec::new(),
            unsynced: Vec::new(),
        };
        // 先保留请求时的候选文件，昂贵的选代校验放在后台，只读这个私有目录。
        for file in files(dir)? {
            let src = dir.join(&file);
            let dst = job.temp.join(&file);
            if generational && crate::generation::is_managed(&file) {
                if link(&src, &dst).is_ok() {
                    continue;
                }
                if job.readers.len() < MAX_OPEN {
                    job.readers.push((File::open(src)?, dst));
                    continue;
                }
            }
            // 侧车可能原地改写，保留打开的句柄也无法冻结其内容。
            io::copy(&mut File::open(src)?, &mut File::create_new(&dst)?)?;
            job.unsynced.push(dst);
        }
        crate::backup_dirs::copy_subdirs(dir, &job.temp)?;
        Ok(job)
    }

    fn publish(mut self, name: String, keep: usize) -> Result<String, SaveError> {
        for (mut src, dst) in self.readers.drain(..) {
            let mut out = File::create_new(dst)?;
            io::copy(&mut src, &mut out)?;
            out.sync_all()?;
        }
        for file in &self.unsynced {
            File::options().write(true).open(file)?.sync_all()?;
        }
        if !is_real_file(&self.temp.join("world.txt")) {
            return Err(SaveError::Corrupt("备份缺少 world.txt".into()));
        }
        if self.generational {
            let keep_files = crate::gens_ops::committed_files(&self.temp)?;
            for file in files(&self.temp)? {
                if crate::generation::is_managed(&file) && !keep_files.contains(&file) {
                    fs::remove_file(self.temp.join(file))?;
                }
            }
        }
        DirIo::new(&self.temp)?.fsync_dir()?;
        let backups = self.temp.parent().unwrap().to_owned();
        let target = backups.join(&name);
        if path_occupied(&target)? {
            return Err(SaveError::Corrupt(format!("备份已存在：{name}")));
        }
        fs::rename(&self.temp, target)?;
        self.temp.clear();
        DirIo::new(&backups)?.fsync_dir()?;
        if keep > 0 {
            prune_regular_backups(&backups, keep)?;
        }
        Ok(name)
    }
}

/// 固定请求时的文件并在后台校验、复制和发布，`join` 得到备份目录名或错误。
///
/// 调用方先完成存档屏障，返回前保持世界静止。返回后允许继续切代和回收。
/// 不可变文件优先硬链接。侧车、旧布局和超过句柄预算的回退文件在返回前复制。
/// 丢弃句柄不会取消后台任务，退出进程前需要确认成功时应等待 `join`。
pub fn create_backup_background(
    world_dir: impl Into<PathBuf>,
    stamp: u64,
    keep_last: usize,
) -> JoinHandle<Result<String, SaveError>> {
    launch(
        world_dir.into(),
        stamp,
        keep_last,
        |a, b| fs::hard_link(a, b),
        || {},
    )
}

fn launch(
    dir: PathBuf,
    stamp: u64,
    keep_last: usize,
    link: Link,
    before_copy: impl FnOnce() + Send + 'static,
) -> JoinHandle<Result<String, SaveError>> {
    let name = format!("b.{stamp}");
    let frozen = Frozen::capture(&dir, &name, link);
    thread::Builder::new()
        .name("mw-save-backup".into())
        .spawn(move || {
            let job = frozen?;
            before_copy();
            job.publish(name, keep_last)
        })
        .expect("启动备份线程")
}

#[cfg(test)]
mod tests;
