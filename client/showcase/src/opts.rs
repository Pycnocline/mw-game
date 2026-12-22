//! 命令行参数。

use mw_showcase::mega;
use std::path::PathBuf;

/// 用法说明。
pub const USAGE: &str =
    "mw-showcase --out DIR [--seed N] [--run-ms MS] [--commit TEXT] [--mega N] [--vista all|标识] | --check-coverage";

/// 解析好的参数。
pub struct Opts {
    pub out: Option<PathBuf>,
    pub seed: i64,
    pub run_ms: u64,
    pub commit: String,
    pub check_only: bool,
    pub mega: usize,
    pub vista: Option<String>,
}

/// 读命令行。
pub fn parse() -> Result<Opts, String> {
    let mut o = Opts {
        out: None,
        seed: 1,
        run_ms: 30_000,
        commit: "本地".into(),
        check_only: false,
        mega: mega::DEFAULT_TARGET,
        vista: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} 缺少参数"));
        match flag.as_str() {
            "--out" => o.out = Some(value()?.into()),
            "--seed" => o.seed = value()?.parse().map_err(|_| "--seed 需要整数")?,
            "--run-ms" => o.run_ms = value()?.parse().map_err(|_| "--run-ms 需要整数")?,
            "--commit" => o.commit = value()?,
            "--mega" => o.mega = value()?.parse().map_err(|_| "--mega 需要整数")?,
            "--vista" => o.vista = Some(value()?),
            "--check-coverage" => o.check_only = true,
            _ => return Err(format!("未知参数 {flag}\n{USAGE}")),
        }
    }
    Ok(o)
}
