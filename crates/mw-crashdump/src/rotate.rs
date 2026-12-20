//! 转储目录的保留策略：按修改时间淘汰最旧的转储。

use std::fs;
use std::io;
use std::path::Path;
use std::time::SystemTime;

/// 淘汰最旧的 `.dmp` 文件，直到个数不超过 `keep_files` 且总字节不超过 `max_bytes`。
///
/// 目录不存在视为无事可做；只处理扩展名为 `.dmp` 的文件，返回删除的个数。
pub fn prune(dir: &Path, keep_files: usize, max_bytes: u64) -> io::Result<usize> {
    let entries = match fs::read_dir(dir) {
        Ok(it) => it,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e),
    };
    let mut files: Vec<(SystemTime, String, u64)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_file() && name.ends_with(".dmp") {
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            files.push((modified, name, meta.len()));
        }
    }
    // 最旧的排前面；时间相同按文件名（含时间戳）排序，保证结果确定。
    files.sort();
    let mut total: u64 = files.iter().map(|f| f.2).sum();
    let mut count = files.len();
    let mut removed = 0;
    for (_, name, len) in &files {
        if count <= keep_files && total <= max_bytes {
            break;
        }
        if fs::remove_file(dir.join(name)).is_ok() {
            removed += 1;
        }
        count -= 1;
        total = total.saturating_sub(*len);
    }
    Ok(removed)
}
