//! 百分位统计、进程内存读取与主机环境采集。

/// 按升序排列的百分位汇总（微秒）。不丢弃任何慢样本。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Percentiles {
    pub count: usize,
    pub min_us: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
    pub mean_us: f64,
}

/// 按 ADR 0005 口径取升序第 `p` 百分位：下标 `(n * p).div_ceil(100) - 1`。
/// 输入切片会被原地升序排序；空切片返回 `None`。
pub fn percentile_us(samples: &mut [u64], p: usize) -> Option<u64> {
    if samples.is_empty() {
        return None;
    }
    let p = p.clamp(1, 100);
    samples.sort_unstable();
    let idx = (samples.len() * p).div_ceil(100).saturating_sub(1);
    Some(samples[idx.min(samples.len() - 1)])
}

/// 对全部成功样本计算最小值、P50、P95、P99、最大值与均值。
pub fn summarize_us(raw: &[u64]) -> Percentiles {
    if raw.is_empty() {
        return Percentiles::default();
    }
    let mut sorted = raw.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    let pick = |p: usize| {
        let idx = (n * p).div_ceil(100).saturating_sub(1);
        sorted[idx.min(n - 1)]
    };
    let sum: u128 = sorted.iter().map(|&v| u128::from(v)).sum();
    Percentiles {
        count: n,
        min_us: sorted[0],
        p50_us: pick(50),
        p95_us: pick(95),
        p99_us: pick(99),
        max_us: sorted[n - 1],
        mean_us: sum as f64 / n as f64,
    }
}

/// 微秒转毫秒（保留高精度，展示时再格式化）。
pub fn us_to_ms(us: u64) -> f64 {
    us as f64 / 1000.0
}

/// 读取当前进程峰值常驻内存（KiB）。Linux 读 `/proc/self/status` 的 `VmHWM`（退化到 `VmRSS`）。
pub fn peak_rss_kib() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/self/status").ok()?;
        let parse_key = |key: &str| {
            text.lines()
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse::<u64>().ok())
        };
        parse_key("VmHWM:").or_else(|| parse_key("VmRSS:"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// 采集的主机与构建元信息。
#[derive(Clone, Debug, Default)]
pub struct HostInfo {
    pub os: String,
    pub arch: String,
    pub cpu_model: String,
    pub logical_cpus: usize,
    pub mem_total_kib: Option<u64>,
    pub profile: String,
    pub features: String,
    pub git_commit: String,
}

impl HostInfo {
    pub fn collect() -> Self {
        let logical_cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
        .to_string();
        let mut feats = Vec::new();
        if cfg!(feature = "factory") {
            feats.push("factory");
        }
        if cfg!(feature = "vault") {
            feats.push("vault");
        }
        let features = if feats.is_empty() {
            "sandbox-only".to_string()
        } else {
            feats.join(",")
        };
        let git_commit = std::process::Command::new("git")
            .args(["rev-parse", "--short", "HEAD"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|| "unknown".to_string());
        Self {
            os: read_os_string(),
            arch: std::env::consts::ARCH.to_string(),
            cpu_model: read_cpu_model(),
            logical_cpus,
            mem_total_kib: read_mem_total_kib(),
            profile,
            features,
            git_commit,
        }
    }
}

fn read_os_string() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/version") {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return trimmed.chars().take(120).collect();
            }
        }
    }
    std::env::consts::OS.to_string()
}

fn read_cpu_model() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/cpuinfo") {
            if let Some(line) = text.lines().find(|l| l.starts_with("model name")) {
                if let Some((_, val)) = line.split_once(':') {
                    return val.trim().to_string();
                }
            }
        }
    }
    "unknown".to_string()
}

fn read_mem_total_kib() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
        line.split_whitespace().nth(1)?.parse::<u64>().ok()
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}
