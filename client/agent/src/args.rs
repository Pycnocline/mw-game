//! 命令行参数解析。

use std::path::PathBuf;

/// `mw-agent` 启动参数。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// 新建世界的随机种子。
    pub seed: Option<i64>,
    /// 试玩场景标识（见 `mw_trials::TRIALS`）。
    pub trial: Option<String>,
    /// 是否以创造模式开局。
    pub creative: bool,
    /// 新建普通世界时使用超平坦预设。
    pub flat: bool,
    /// 存档目录；省略时在系统临时目录创建并在退出时清理。
    pub world: Option<PathBuf>,
    /// 探针监听端口；省略或为 0 时由系统分配。
    pub port: u16,
    /// JSONL 脚本文件路径；指定后不开探针，逐行执行并打印应答。
    pub script: Option<PathBuf>,
}

impl Args {
    /// 从命令行参数列表解析（不含程序名）。
    pub fn parse<I, S>(iter: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut args = Self::default();
        let mut it = iter.into_iter().map(|s| s.as_ref().to_owned());
        while let Some(flag) = it.next() {
            match flag.as_str() {
                "--seed" => {
                    let v = next_val(&mut it, "--seed")?;
                    args.seed = Some(
                        v.parse::<i64>()
                            .map_err(|_| format!("--seed 需要整数，收到：{v}"))?,
                    );
                }
                "--trial" => {
                    args.trial = Some(next_val(&mut it, "--trial")?);
                }
                "--creative" => {
                    args.creative = true;
                }
                "--flat" => {
                    args.flat = true;
                }
                "--world" => {
                    args.world = Some(PathBuf::from(next_val(&mut it, "--world")?));
                }
                "--port" => {
                    let v = next_val(&mut it, "--port")?;
                    args.port = v
                        .parse::<u16>()
                        .map_err(|_| format!("--port 需要 0..=65535 的整数，收到：{v}"))?;
                }
                "--script" => {
                    args.script = Some(PathBuf::from(next_val(&mut it, "--script")?));
                }
                other => return Err(format!("未知启动参数：{other}")),
            }
        }
        Ok(args)
    }
}

fn next_val(it: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    it.next().ok_or_else(|| format!("参数 {flag} 缺少取值"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_all_flags() {
        let parsed = Args::parse([
            "--seed",
            "42",
            "--trial",
            "console",
            "--creative",
            "--flat",
            "--world",
            "/tmp/w",
            "--port",
            "9123",
            "--script",
            "a.jsonl",
        ])
        .unwrap();
        assert_eq!(parsed.seed, Some(42));
        assert_eq!(parsed.trial.as_deref(), Some("console"));
        assert!(parsed.creative);
        assert!(parsed.flat);
        assert_eq!(parsed.world, Some(PathBuf::from("/tmp/w")));
        assert_eq!(parsed.port, 9123);
        assert_eq!(parsed.script, Some(PathBuf::from("a.jsonl")));
    }

    #[test]
    fn reject_bad_flags() {
        assert!(Args::parse(["--unknown"]).is_err());
        assert!(Args::parse(["--seed", "abc"]).is_err());
        assert!(Args::parse(["--port"]).is_err());
    }
}
