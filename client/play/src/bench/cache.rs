//! 临时存档目录管理、目录复制以及 Linux 冷缓存清理（无额外依赖）。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// 创建唯一临时目录，析构时自动删除。
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn create(prefix: &str) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("{prefix}-{pid}-{nanos}-{seq}"));
        std::fs::create_dir_all(&path)
            .map_err(|e| format!("无法创建临时目录 {}: {e}", path.display()))?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// 递归复制目录内容。
pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<u64, String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("无法创建目录 {}: {e}", dst.display()))?;
    let mut bytes = 0u64;
    for entry in
        std::fs::read_dir(src).map_err(|e| format!("无法读取目录 {}: {e}", src.display()))?
    {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            bytes += copy_dir_recursive(&from, &to)?;
        } else if ty.is_file() {
            bytes += std::fs::copy(&from, &to)
                .map_err(|e| format!("复制 {} -> {} 失败: {e}", from.display(), to.display()))?;
        }
    }
    Ok(bytes)
}

/// 顺序读取目录内所有文件以预热页缓存。
pub fn warm_dir_cache(dir: &Path) -> Result<(usize, u64), String> {
    let mut files = 0usize;
    let mut bytes = 0u64;
    walk_files(dir, &mut |path| {
        let data =
            std::fs::read(path).map_err(|e| format!("预热读取 {} 失败: {e}", path.display()))?;
        files += 1;
        bytes += data.len() as u64;
        Ok(())
    })?;
    Ok((files, bytes))
}

/// 尝试释放存档目录内文件的页缓存（在计时期外调用）。
/// 返回实际执行的方式说明，确保报告可复核。
pub fn drop_dir_cache(dir: &Path) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    {
        const PY: &str = r#"
import os, sys
root = sys.argv[1]
count = 0
total = 0
for base, _, names in os.walk(root):
    for name in names:
        path = os.path.join(base, name)
        fd = os.open(path, os.O_RDONLY)
        try:
            st = os.fstat(fd)
            os.fsync(fd)
            os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED)
            count += 1
            total += st.st_size
        finally:
            os.close(fd)
print(f"{count} {total}")
"#;
        let out = std::process::Command::new("python3")
            .args(["-c", PY])
            .arg(dir)
            .output();
        match out {
            Ok(o) if o.status.success() => {
                let info = String::from_utf8_lossy(&o.stdout).trim().to_string();
                Ok(format!("linux_posix_fadvise_dontneed ({info} files/bytes)"))
            }
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                Ok(format!("fresh_copy_no_fadvise (python3 error: {err})"))
            }
            Err(e) => Ok(format!("fresh_copy_no_fadvise (python3 unavailable: {e})")),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = dir;
        Ok("fresh_copy_no_fadvise (non-linux)".to_string())
    }
}

fn walk_files(dir: &Path, f: &mut impl FnMut(&Path) -> Result<(), String>) -> Result<(), String> {
    for entry in
        std::fs::read_dir(dir).map_err(|e| format!("无法读取目录 {}: {e}", dir.display()))?
    {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let path = entry.path();
        if ty.is_dir() {
            walk_files(&path, f)?;
        } else if ty.is_file() {
            f(&path)?;
        }
    }
    Ok(())
}
