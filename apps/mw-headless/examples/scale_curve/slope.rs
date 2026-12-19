//! 内存斜率判定：固定游戏刻预算，按刻采样存活字节与分配次数，最小二乘拟合每千刻斜率。
//! 三个工作区的 `mem_slope` 示例用 `#[path]` 共用本文件，只依赖标准库。
use super::alloc;

/// 一次测量的采样序列。
#[derive(Default)]
pub struct Series {
    /// 采样点的游戏刻。
    pub ticks: Vec<f64>,
    /// 窗口内存活字节净变化。
    pub live: Vec<f64>,
    /// 窗口内累计分配次数。
    pub allocs: Vec<f64>,
}

impl Series {
    /// 记录一个采样点，须在 `alloc::start()` 之后调用。
    pub fn sample(&mut self, tick: u64) {
        let c = alloc::read();
        self.ticks.push(tick as f64);
        self.live.push(c.live as f64);
        self.allocs.push(c.allocs as f64);
    }
}

/// 判定结果。
pub struct Verdict {
    /// 存活字节每千刻的拟合斜率。
    pub live_per_1k: f64,
    /// 分配次数每千刻的拟合斜率，只作辅助。
    pub allocs_per_1k: f64,
    /// 存活字节拟合的决定系数，越接近 1 越像线性上涨。
    pub r2: f64,
    /// 是否判为持续上涨。
    pub grew: bool,
}

/// 单变量最小二乘，返回斜率与决定系数。
pub fn fit(x: &[f64], y: &[f64]) -> (f64, f64) {
    let n = x.len() as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let sxx: f64 = x.iter().map(|v| (v - mx).powi(2)).sum();
    let sxy: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let syy: f64 = y.iter().map(|v| (v - my).powi(2)).sum();
    let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };
    let r2 = if syy > 0.0 {
        sxy * sxy / (sxx * syy)
    } else {
        0.0
    };
    (slope, r2)
}

/// 斜率超过 `limit_per_1k` 字节且 r² 不低于 0.8 才判为上涨，
/// 这样一次性的缓存填充和分配器抖动不会误报。
pub fn judge(s: &Series, limit_per_1k: f64) -> Verdict {
    let (live, r2) = fit(&s.ticks, &s.live);
    let (allocs, _) = fit(&s.ticks, &s.allocs);
    Verdict {
        live_per_1k: live * 1000.0,
        allocs_per_1k: allocs * 1000.0,
        r2,
        grew: live * 1000.0 > limit_per_1k && r2 >= 0.8,
    }
}

/// 进程常驻内存 KiB，仅作辅助诊断（分配器会保留已释放页）；非 Linux 返回空。
pub fn vm_rss_kb() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = text.lines().find(|l| l.starts_with("VmRSS:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// 预算：预热刻数、测量刻数、采样间隔，默认 2000 + 12000（20 刻/秒即 10 游戏分钟）。
#[derive(Clone, Copy)]
pub struct Budget {
    /// 预热刻数，不计入拟合。
    pub warmup: u64,
    /// 测量刻数。
    pub measure: u64,
    /// 采样间隔刻数。
    pub every: u64,
}

impl Budget {
    /// 默认预算。
    pub const DEFAULT: Budget = Budget {
        warmup: 2_000,
        measure: 12_000,
        every: 500,
    };

    /// 先预热，再开始计数并在测量窗口内按间隔采样。`tick` 推进一刻。
    pub fn run(&self, mut tick: impl FnMut(u64)) -> Series {
        for t in 0..self.warmup {
            tick(t);
        }
        alloc::start();
        let mut series = Series::default();
        series.sample(0);
        for t in 1..=self.measure {
            tick(self.warmup + t);
            if t % self.every == 0 {
                series.sample(t);
            }
        }
        alloc::stop();
        series
    }
}

/// 一行 JSON：场景名、期望、判定与读数。
pub fn json_line(name: &str, expect_growth: bool, v: &Verdict, rss: Option<u64>) -> String {
    format!(
        r#"{{"scenario":"{name}","expect_growth":{expect_growth},"grew":{},"live_bytes_per_1k_ticks":{:.1},"allocs_per_1k_ticks":{:.1},"r2":{:.4},"vm_rss_kb":{}}}"#,
        v.grew,
        v.live_per_1k,
        v.allocs_per_1k,
        v.r2,
        rss.map_or("null".into(), |k| k.to_string())
    )
}
