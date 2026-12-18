//! 逐线程 CPU 采样。Linux 读 `/proc/self/task`，Windows 用线程快照与 `GetThreadTimes`，
//! macOS 用 Mach 线程信息（见 `threads_os`）。其他平台返回空列表。
//!
//! 两次采样之间按累计 CPU 时间之差算出每个线程的占用，100% 表示占满一个核。
//! 用来分辨瓶颈在主线程、流式加载线程还是网格线程。

use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
pub struct ThreadCpu {
    pub tid: u64,
    pub name: String,
    pub cpu_percent: f64,
    pub total_ms: u64,
}

/// 解析 `/proc/<pid>/task/<tid>/stat` 的一行：线程名和用户态加内核态节拍数。
/// 线程名放在括号里且可含空格与括号，所以从最后一个右括号起算后续字段。
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_stat(line: &str) -> Option<(String, u64)> {
    let open = line.find('(')?;
    let close = line.rfind(')')?;
    let rest: Vec<&str> = line.get(close + 1..)?.split_whitespace().collect();
    // 右括号之后：状态是第 0 项，utime 与 stime 是第 11、12 项。
    let user: u64 = rest.get(11)?.parse().ok()?;
    let sys: u64 = rest.get(12)?.parse().ok()?;
    Some((line.get(open + 1..close)?.to_string(), user + sys))
}

#[derive(Default)]
pub struct ThreadSampler {
    prev: HashMap<u64, (u64, Instant)>,
    /// 上一次采样的时刻；两次采样之间新出现的线程从零算起。
    last: Option<Instant>,
    pub latest: Vec<ThreadCpu>,
}

impl ThreadSampler {
    pub fn sample(&mut self) {
        let now = Instant::now();
        let mut out = Vec::new();
        let mut seen = HashMap::new();
        for raw in crate::threads_os::read() {
            let before_at = match self.prev.get(&raw.tid) {
                Some(&(us, at)) => Some((us, at)),
                // 两次采样之间新出现的线程从零算起。
                None => self.last.map(|at| (0, at)),
            };
            let percent = before_at.map_or(0.0, |(before, at)| {
                let wall_us = (now - at).as_micros().max(1000) as f64;
                raw.cpu_us.saturating_sub(before) as f64 / wall_us * 100.0
            });
            seen.insert(raw.tid, (raw.cpu_us, now));
            out.push(ThreadCpu {
                tid: raw.tid,
                name: raw.name,
                cpu_percent: (percent * 10.0).round() / 10.0,
                total_ms: raw.cpu_us / 1000,
            });
        }
        out.sort_by(|a, b| {
            b.cpu_percent
                .total_cmp(&a.cpu_percent)
                .then(b.total_ms.cmp(&a.total_ms))
        });
        self.prev = seen;
        self.last = Some(now);
        self.latest = out;
    }

    pub fn to_json(&self) -> Value {
        let total: f64 = self.latest.iter().map(|t| t.cpu_percent).sum();
        json!({
            "supported": cfg!(any(target_os = "linux", windows, target_os = "macos")),
            "process_cpu_percent": (total * 10.0).round() / 10.0,
            "threads": self.latest.iter().map(|t| json!({
                "tid": t.tid, "name": t.name, "cpu_percent": t.cpu_percent, "cpu_total_ms": t.total_ms,
            })).collect::<Vec<_>>(),
        })
    }
}
