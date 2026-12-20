//! 代文件存档的 I/O 抽象：每个会改变持久状态的操作都是一个可注入故障的步骤。

use crate::error::SaveError;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

/// 存档目录上的最小文件操作集合。名字都是目录内的平名，不含路径分隔符。
///
/// 持久性约定：`write_file` 之后内容只在 `fsync_file` 后才保证落盘；
/// `rename`、`remove` 之后目录项变化只在 `fsync_dir` 后才保证落盘。
pub trait SaveIo {
    /// 列出目录里的全部文件名。
    fn list(&self) -> Result<Vec<String>, SaveError>;
    /// 读整个文件。
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError>;
    /// 文件字节数；不存在返回 `None`。
    fn len(&self, name: &str) -> Result<Option<u64>, SaveError>;
    /// 创建（或截断）文件并写入内容，不保证落盘。
    fn write_file(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError>;
    /// 把文件内容刷到持久介质。
    fn fsync_file(&mut self, name: &str) -> Result<(), SaveError>;
    /// 改名。目标已存在时由实现决定（提交协议从不覆盖已有文件）。
    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError>;
    /// 原子替换目标文件（允许覆盖已有目标，用于旧布局导入时替换 `world.txt` 桩）。
    fn replace(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        self.rename(from, to)
    }
    /// 删除文件，不存在不算错。
    fn remove(&mut self, name: &str) -> Result<(), SaveError>;
    /// 把目录项变化刷到持久介质。不支持目录同步的平台上是空操作。
    fn fsync_dir(&mut self) -> Result<(), SaveError>;
}

impl<T: SaveIo> SaveIo for &mut T {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        (**self).list()
    }
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        (**self).read(name)
    }
    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        (**self).len(name)
    }
    fn write_file(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError> {
        (**self).write_file(name, bytes)
    }
    fn fsync_file(&mut self, name: &str) -> Result<(), SaveError> {
        (**self).fsync_file(name)
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        (**self).rename(from, to)
    }
    fn replace(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        (**self).replace(from, to)
    }
    fn remove(&mut self, name: &str) -> Result<(), SaveError> {
        (**self).remove(name)
    }
    fn fsync_dir(&mut self) -> Result<(), SaveError> {
        (**self).fsync_dir()
    }
}

/// 真实目录上的实现。
pub struct DirIo {
    dir: PathBuf,
    readonly: bool,
}

impl DirIo {
    /// 打开（必要时创建）可写目录。
    pub fn new(dir: impl Into<PathBuf>) -> Result<Self, SaveError> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        Ok(Self {
            dir,
            readonly: false,
        })
    }

    /// 只读打开已存在的目录：不创建目录，也拒绝一切写、改名、删除与同步操作。
    pub fn open_readonly(dir: impl Into<PathBuf>) -> Result<Self, SaveError> {
        let dir = dir.into();
        if !fs::metadata(&dir)?.is_dir() {
            return Err(SaveError::Io(std::io::Error::new(
                std::io::ErrorKind::NotADirectory,
                format!("不是目录：{}", dir.display()),
            )));
        }
        Ok(Self {
            dir,
            readonly: true,
        })
    }

    fn ensure_writable(&self) -> Result<(), SaveError> {
        if self.readonly {
            return Err(SaveError::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "只读存档不能写入",
            )));
        }
        Ok(())
    }
}

impl SaveIo for DirIo {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        let mut out = Vec::new();
        for e in fs::read_dir(&self.dir)? {
            let e = e?;
            if e.file_type()?.is_file() {
                if let Some(n) = e.file_name().to_str() {
                    out.push(n.to_string());
                }
            }
        }
        out.sort();
        Ok(out)
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        Ok(fs::read(self.dir.join(name))?)
    }

    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        match fs::metadata(self.dir.join(name)) {
            Ok(m) => Ok(Some(m.len())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn write_file(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.ensure_writable()?;
        let mut f = fs::File::create(self.dir.join(name))?;
        f.write_all(bytes)?;
        Ok(())
    }

    fn fsync_file(&mut self, name: &str) -> Result<(), SaveError> {
        self.ensure_writable()?;
        // Windows 的 FlushFileBuffers 需要写权限，只读句柄会得到 Access is denied。
        fs::OpenOptions::new()
            .write(true)
            .open(self.dir.join(name))?
            .sync_all()?;
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        self.ensure_writable()?;
        fs::rename(self.dir.join(from), self.dir.join(to))?;
        Ok(())
    }

    fn remove(&mut self, name: &str) -> Result<(), SaveError> {
        self.ensure_writable()?;
        match fs::remove_file(self.dir.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    fn fsync_dir(&mut self) -> Result<(), SaveError> {
        self.ensure_writable()?;
        // 非 POSIX 平台对目录句柄调用 sync_all 会被拒绝，这里只在 unix 上做。
        #[cfg(unix)]
        fs::File::open(&self.dir)?.sync_all()?;
        Ok(())
    }
}
