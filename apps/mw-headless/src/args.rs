//! 运行器启动参数。存档世界使用已有种子。

use mw_mod_power::Strategy;
use std::path::PathBuf;

pub(crate) const HELP: &str = "mw-headless [--seed N | --load DIR] [--save DIR] [--log FILE]
            [--steps N] [--threads N] [--allocator flow|opt] [--disable base:power]
--modules all 加载玩法模块，--shards DIR 另加载分片。动作前可指定 base:系统名。
--bench module/ 测量全部模块或按名称筛选。--bench scale 比较 1、2、4、8 线程。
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
    pub shards: Option<PathBuf>,
    pub bench: Option<String>,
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
        shards: None,
        bench: None,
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
            "--modules" if value == "all" => opt.gameplay = true,
            "--shards" => {
                opt.gameplay = true;
                opt.shards = Some(value.into())
            }
            "--bench" => opt.bench = Some(value.to_str().ok_or_else(bad)?.into()),
            _ => return Err(bad()),
        }
    }
    if opt.seed.is_some() && opt.load.is_some() {
        return Err("--load 使用存档种子，不能同时指定 --seed".into());
    }
    Ok(Some(opt))
}
