//! ADR 0005 基准配置与命令行参数解析。

use std::path::PathBuf;

/// 运行模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchMode {
    Headless,
    Desktop,
}

impl BenchMode {
    pub fn as_str(self) -> &'static str {
        match self {
            BenchMode::Headless => "headless",
            BenchMode::Desktop => "desktop",
        }
    }
}

/// 缓存测试模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheMode {
    Warm,
    Cold,
    Both,
}

impl CacheMode {
    pub fn as_str(self) -> &'static str {
        match self {
            CacheMode::Warm => "warm",
            CacheMode::Cold => "cold",
            CacheMode::Both => "both",
        }
    }
}

/// 基准配置参数。
#[derive(Clone, Debug)]
pub struct BenchConfig {
    pub mode: BenchMode,
    pub resolution: [u32; 2],
    pub runs: usize,
    pub threads: Vec<usize>,
    pub seed: i64,
    pub radius_h: i32,
    pub radius_v: i32,
    pub explore_secs: u64,
    pub explore_runs: usize,
    pub paced_realtime: bool,
    pub cache: CacheMode,
    pub timeout_secs: u64,
    pub out_json: Option<PathBuf>,
    pub out_md: Option<PathBuf>,
}

impl Default for BenchConfig {
    fn default() -> Self {
        Self {
            mode: BenchMode::Headless,
            resolution: [1920, 1080],
            runs: 20,
            threads: vec![1, auto_threads()],
            seed: 2026,
            radius_h: 8,
            radius_v: 6,
            explore_secs: 120,
            explore_runs: 1,
            paced_realtime: true,
            cache: CacheMode::Both,
            timeout_secs: 120,
            out_json: None,
            out_md: None,
        }
    }
}

/// 默认自动并发线程数（与 `StreamConfig::default` 一致）。
pub fn auto_threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).max(1))
}

/// 解析命令行参数（不含程序名与 `--bench` 触发旗标）。
pub fn parse_args(args: &[String]) -> Result<BenchConfig, String> {
    let mut cfg = BenchConfig::default();
    let mut i = 0;
    let next = |args: &[String], i: &mut usize, flag: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i)
            .cloned()
            .ok_or_else(|| format!("参数 {flag} 缺少取值"))
    };
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--bench" => {}
            "--mode" => {
                let v = next(args, &mut i, arg)?;
                cfg.mode = match v.as_str() {
                    "headless" => BenchMode::Headless,
                    "desktop" => BenchMode::Desktop,
                    _ => return Err(format!("未知 --mode：{v}")),
                };
            }
            "--resolution" => {
                let v = next(args, &mut i, arg)?;
                let (w, h) = v
                    .split_once('x')
                    .ok_or_else(|| format!("无效分辨率 {v}，应为 WxH"))?;
                cfg.resolution = [
                    w.parse().map_err(|_| format!("无效宽度：{w}"))?,
                    h.parse().map_err(|_| format!("无效高度：{h}"))?,
                ];
            }
            "--runs" => cfg.runs = parse_usize(&next(args, &mut i, arg)?, arg)?,
            "--explore-runs" => cfg.explore_runs = parse_usize(&next(args, &mut i, arg)?, arg)?,
            "--threads" => cfg.threads = parse_threads(&next(args, &mut i, arg)?)?,
            "--seed" => {
                let v = next(args, &mut i, arg)?;
                cfg.seed = v.parse().map_err(|_| format!("无效 --seed：{v}"))?;
            }
            "--radius" => cfg.radius_h = parse_i32(&next(args, &mut i, arg)?, arg)?,
            "--radius-v" => cfg.radius_v = parse_i32(&next(args, &mut i, arg)?, arg)?,
            "--explore-secs" => {
                let v = next(args, &mut i, arg)?;
                cfg.explore_secs = v.parse().map_err(|_| format!("无效 --explore-secs：{v}"))?;
            }
            "--timeout-secs" => {
                let v = next(args, &mut i, arg)?;
                cfg.timeout_secs = v.parse().map_err(|_| format!("无效 --timeout-secs：{v}"))?;
            }
            "--unpaced" => cfg.paced_realtime = false,
            "--cache" => {
                let v = next(args, &mut i, arg)?;
                cfg.cache = match v.as_str() {
                    "warm" => CacheMode::Warm,
                    "cold" => CacheMode::Cold,
                    "both" => CacheMode::Both,
                    _ => return Err(format!("未知 --cache：{v}")),
                };
            }
            "--out" => cfg.out_json = Some(PathBuf::from(next(args, &mut i, arg)?)),
            "--md" => cfg.out_md = Some(PathBuf::from(next(args, &mut i, arg)?)),
            other => return Err(format!("未知参数：{other}")),
        }
        i += 1;
    }
    if cfg.runs == 0 {
        return Err("--runs 必须大于 0".to_string());
    }
    if cfg.threads.is_empty() {
        return Err("--threads 不能为空".to_string());
    }
    Ok(cfg)
}

fn parse_usize(v: &str, flag: &str) -> Result<usize, String> {
    v.parse().map_err(|_| format!("无效 {flag}：{v}"))
}

fn parse_i32(v: &str, flag: &str) -> Result<i32, String> {
    v.parse().map_err(|_| format!("无效 {flag}：{v}"))
}

fn parse_threads(spec: &str) -> Result<Vec<usize>, String> {
    let mut out = Vec::new();
    for part in spec.split(',') {
        let s = part.trim();
        let n = if s == "auto" {
            auto_threads()
        } else {
            s.parse::<usize>()
                .map_err(|_| format!("无效线程数：{s}"))?
                .max(1)
        };
        if !out.contains(&n) {
            out.push(n);
        }
    }
    Ok(out)
}
