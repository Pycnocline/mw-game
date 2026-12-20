//! 转储开关、目录与保留上限。

use std::path::PathBuf;

/// 开启转储的环境变量名；值为 `1`、`true`、`on`（不区分大小写）时开启。
pub const ENV_ENABLE: &str = "MW_DUMP";
/// 覆盖保留文件个数的环境变量名。
pub const ENV_MAX_FILES: &str = "MW_DUMP_MAX_FILES";

/// 默认保留的转储个数。
const DEFAULT_MAX_FILES: usize = 3;
/// 默认转储目录总字节上限（1 GiB）。
const DEFAULT_MAX_BYTES: u64 = 1 << 30;

/// 转储配置。
#[derive(Clone, Debug)]
pub struct DumpConfig {
    /// 是否在崩溃时写转储；默认关闭。
    pub enabled: bool,
    /// 转储输出目录，只写本地。
    pub dir: PathBuf,
    /// 目录中最多保留的转储个数，写入新转储前先淘汰最旧的。
    pub max_files: usize,
    /// 目录中转储的总字节上限，超出时淘汰最旧的。
    pub max_total_bytes: u64,
}

impl DumpConfig {
    /// 以默认上限创建配置，转储默认关闭。
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            enabled: false,
            dir: dir.into(),
            max_files: DEFAULT_MAX_FILES,
            max_total_bytes: DEFAULT_MAX_BYTES,
        }
    }

    /// 在默认值上读取环境变量 [`ENV_ENABLE`] 与 [`ENV_MAX_FILES`]。
    pub fn from_env(dir: impl Into<PathBuf>) -> Self {
        let mut cfg = Self::new(dir);
        cfg.enabled = std::env::var(ENV_ENABLE).is_ok_and(|v| parse_flag(&v));
        if let Some(n) = std::env::var(ENV_MAX_FILES)
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
        {
            cfg.max_files = n.max(1);
        }
        cfg
    }
}

/// 解析开关取值。
fn parse_flag(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "on"
    )
}

/// 与崩溃报告 `crash-<stamp>.txt` 配对的转储文件名。
pub fn dump_file_name(stamp: u64) -> String {
    format!("crash-{stamp}.dmp")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_values() {
        assert!(parse_flag("1") && parse_flag(" On ") && parse_flag("TRUE"));
        assert!(!parse_flag("0") && !parse_flag("") && !parse_flag("yes"));
    }

    #[test]
    fn default_is_off() {
        let cfg = DumpConfig::new("x");
        assert!(!cfg.enabled);
        assert_eq!(dump_file_name(7), "crash-7.dmp");
    }
}
