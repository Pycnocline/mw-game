//! 卡顿自动留存：某一帧太慢时，等几帧再把最近几秒存成文件。

use crate::recorder::{capture, now_ns, recording};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::Arc;

/// 卡顿之后再录这么多帧才存，能看到它怎么恢复。
const AFTER: u32 = 30;
/// 两次留存至少隔这么久，免得一直卡时写满硬盘。
const COOLDOWN_NS: u64 = 10_000_000_000;

/// 由主循环持有，每帧喂一次帧时间。
pub struct Flight {
    dir: PathBuf,
    meta: Vec<(String, String)>,
    limit_ns: u64,
    keep: usize,
    /// 还要等几帧，和触发它的帧时间。
    pending: Option<(u32, u64)>,
    next_allowed: u64,
    saving: Arc<AtomicBool>,
}

impl Flight {
    /// 超过 `limit_ms` 的帧触发留存，存到 `dir`，最多留最新的 `keep` 份。
    pub fn new(dir: PathBuf, limit_ms: u32, keep: usize, meta: Vec<(String, String)>) -> Self {
        Self {
            dir,
            meta,
            limit_ns: u64::from(limit_ms) * 1_000_000,
            keep: keep.max(1),
            pending: None,
            next_allowed: 0,
            saving: Arc::default(),
        }
    }

    /// 传入 [`frame`](crate::frame) 的返回值，减去主动等待的部分。真正的读取和写盘在后台线程做。
    pub fn frame(&mut self, elapsed_ns: Option<u64>) {
        let Some(ns) = elapsed_ns.filter(|_| recording()) else {
            self.pending = None;
            return;
        };
        self.pending = match self.pending.take() {
            None if ns >= self.limit_ns && now_ns() >= self.next_allowed => Some((AFTER, ns)),
            Some((0, worst)) => {
                self.next_allowed = now_ns() + COOLDOWN_NS;
                self.save(worst);
                None
            }
            Some((left, worst)) => Some((left - 1, worst.max(ns))),
            None => None,
        };
    }

    fn save(&self, worst: u64) {
        if self.saving.swap(true, Acquire) {
            return;
        }
        let (dir, keep, mut meta) = (self.dir.clone(), self.keep, self.meta.clone());
        meta.push(("最慢一帧".into(), format!("{:.1} 毫秒", worst as f64 / 1e6)));
        let saving = self.saving.clone();
        let work = move || {
            let mut c = capture();
            c.meta = meta;
            if let Err(e) = store(&dir, keep, &c.encode()) {
                eprintln!("卡顿录制没有存下来：{e}");
            }
            saving.store(false, Release);
        };
        let builder = std::thread::Builder::new().name("trace-save".into());
        if builder.spawn(work).is_err() {
            self.saving.store(false, Release);
        }
    }
}

const PREFIX: &str = "hitch-";
const SUFFIX: &str = ".mwtrace";

/// 序号接着目录里最大的往后排，先写临时文件再改名，读的人不会拿到半份。
fn store(dir: &Path, keep: usize, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut old: Vec<u64> = std::fs::read_dir(dir)?
        .filter_map(|e| {
            let name = e.ok()?.file_name();
            let digits = name.to_str()?.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
            digits.parse().ok()
        })
        .collect();
    old.sort_unstable();
    let path = |n: u64| dir.join(format!("{PREFIX}{n:05}{SUFFIX}"));
    let next = old.last().map_or(1, |n| n + 1);
    let part = dir.join("hitch.part");
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path(next))?;
    old.push(next);
    for n in &old[..old.len().saturating_sub(keep)] {
        std::fs::remove_file(path(*n))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_newest_files_and_leaves_others_alone() {
        let dir = std::env::temp_dir().join(format!("mw-trace-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        for n in 0..4u8 {
            store(&dir, 2, &[n]).unwrap();
        }
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["hitch-00003.mwtrace", "hitch-00004.mwtrace", "notes.txt"]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
