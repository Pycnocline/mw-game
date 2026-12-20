//! 运行器启动参数。存档世界使用已有种子。

use mw_mod_power::Strategy;
use std::path::PathBuf;

/// 仅 `stress` 特性下追加到帮助文本的说明。
#[cfg(feature = "stress")]
pub(crate) const STRESS_HELP: &str =
    "--time-scale N（仅开发与测试构建）每个 --steps 步连续推进 N 拍，总拍数为 steps×N，
结束时在标准错误输出压测摘要：拍/秒、机器步/秒与分系统耗时。不写入存档。";

pub(crate) const HELP: &str = "mw-headless [--seed N | --load DIR] [--save DIR] [--log FILE]
            [--steps N] [--threads N] [--allocator flow|opt] [--disable base:power]
--modules line 只运行电网、单线生产及追帧。
--offline-to 绝对毫秒 [--offline-budget 步数] 在日志回放后按预算结算。
--modules all 加载玩法模块，--shards DIR 另加载分片。动作前可指定 base:系统名。
--bridge-dir DIR 将已授权的年表投递到目录。--console PORT 开启本机只读控制台。
--bench module/ 按名称筛选。--bench scale 测混合场景，--bench industry 测独立产线。
--hotspots FILE [--hotspots-top N] [--hotspots-sample N] 开启 tick 热点检测，运行结束时把
最慢的系统、区域（64 格）和机器写成 JSON（默认前 20 名，每 16 拍抽样区域与机器）。
--world-list ROOT 列出世界与健康状态。
--world-backup DIR [--keep N] 创建滚动备份（默认保留 5 份，0 为全部保留）。
--world-restore DIR BACKUP 从备份恢复并保留 pre-restore 快照。
--world-copy ROOT SRC DST 复制世界。
--world-rename ROOT SRC DST [NAME] 重命名世界目录或显示名。
--world-delete ROOT SLUG --confirm SLUG 二次确认删除世界。
默认种子 1，推进 1 步，每步 50 游戏毫秒，单线程，使用 flow。
--save 新建目录存档，若与 --load 路径相同则更新读入的存档。
日志每行依次是从零开始的绝对步号、玩家、操作号、预期修订、动作、设备编号、功率。
动作 supply 调节发电机 0 至 19，demand 调节负载 0 至 199，功率 0 至 30。
标准错误逐步输出计时，标准输出末行输出状态摘要。";

pub(crate) struct Options {
    pub seed: Option<u64>,
    pub load: Option<PathBuf>,
    pub save: Option<PathBuf>,
    pub log: Option<PathBuf>,
    pub steps: u64,
    pub threads: usize,
    pub strategy: Strategy,
    pub disabled: Vec<String>,
    pub gameplay: bool,
    pub line: bool,
    pub offline_to: Option<u64>,
    pub offline_budget: u32,
    pub shards: Option<PathBuf>,
    pub bridge_dir: Option<PathBuf>,
    pub console: Option<u16>,
    pub bench: Option<String>,
    pub hotspots: Option<PathBuf>,
    pub hotspots_top: usize,
    pub hotspots_sample: u32,
    /// 每个请求步连续推进的拍数。未开 `stress` 特性时恒为 1。
    pub time_scale: u32,
}

pub(crate) fn parse() -> Result<Option<Options>, String> {
    let mut opt = Options {
        seed: None,
        load: None,
        save: None,
        log: None,
        steps: 1,
        threads: 1,
        strategy: Strategy::Flow,
        disabled: Vec::new(),
        gameplay: false,
        line: false,
        offline_to: None,
        offline_budget: 10000,
        shards: None,
        bridge_dir: None,
        console: None,
        bench: None,
        hotspots: None,
        hotspots_top: 20,
        hotspots_sample: 16,
        time_scale: 1,
    };
    let mut args = std::env::args_os().skip(1);
    while let Some(flag) = args.next() {
        let name = flag.to_str().ok_or("无效的参数名称")?;
        if matches!(name, "-h" | "--help") {
            return Ok(None);
        }
        let value = args.next().ok_or_else(|| format!("{name} 缺少参数"))?;
        let bad = || format!("{name} 参数错误 {value:?}");
        match name {
            "--load" => opt.load = Some(value.into()),
            "--save" => opt.save = Some(value.into()),
            "--log" => opt.log = Some(value.into()),
            "--seed" => {
                opt.seed = Some(
                    value
                        .to_str()
                        .and_then(|v| v.parse().ok())
                        .ok_or_else(bad)?,
                )
            }
            "--steps" => {
                opt.steps = value
                    .to_str()
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(bad)?
            }
            "--threads" => {
                opt.threads = value
                    .to_str()
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(bad)?
            }
            "--allocator" if value == "flow" => opt.strategy = Strategy::Flow,
            "--allocator" if value == "opt" => opt.strategy = Strategy::Opt,
            "--disable" => opt.disabled.push(value.to_str().ok_or_else(bad)?.into()),
            "--modules" if value == "line" => opt.line = true,
            "--offline-to" => {
                opt.offline_to = Some(
                    value
                        .to_str()
                        .and_then(|v| v.parse().ok())
                        .ok_or_else(bad)?,
                )
            }
            "--offline-budget" => {
                opt.offline_budget = value
                    .to_str()
                    .and_then(|v| v.parse().ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(bad)?
            }
            "--modules" if value == "all" => opt.gameplay = true,
            "--shards" => {
                opt.gameplay = true;
                opt.shards = Some(value.into())
            }
            "--bridge-dir" => opt.bridge_dir = Some(value.into()),
            "--console" => {
                opt.console = Some(
                    value
                        .to_str()
                        .and_then(|v| v.parse().ok())
                        .ok_or_else(bad)?,
                )
            }
            "--hotspots" => opt.hotspots = Some(value.into()),
            "--hotspots-top" => {
                opt.hotspots_top = value
                    .to_str()
                    .and_then(|v| v.parse().ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(bad)?
            }
            "--hotspots-sample" => {
                opt.hotspots_sample = value
                    .to_str()
                    .and_then(|v| v.parse().ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(bad)?
            }
            #[cfg(feature = "stress")]
            "--time-scale" => {
                opt.time_scale = value
                    .to_str()
                    .and_then(|v| v.parse().ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(bad)?
            }
            "--bench" => opt.bench = Some(value.to_str().ok_or_else(bad)?.into()),
            _ => return Err(bad()),
        }
    }
    if opt.seed.is_some() && opt.load.is_some() {
        return Err("--load 使用存档种子，不能同时指定 --seed".into());
    }
    if (opt.console.is_some() || opt.bridge_dir.is_some())
        && (!opt.gameplay || opt.disabled.iter().any(|s| s == "base:chronicle"))
    {
        return Err("投递与控制台需要启用全套玩法和年表".into());
    }
    if opt.line && opt.gameplay {
        return Err("单线模式不能与全套玩法或分片混用".into());
    }
    if opt.offline_to.is_some()
        && (!(opt.line || opt.gameplay) || opt.disabled.iter().any(|s| s == "base:settle"))
    {
        return Err("离线推进需要装配追帧模块 base:settle".into());
    }
    Ok(Some(opt))
}
