//! `live` 的定时备份选项。

use crate::USAGE;
use anyhow::{ensure, Context, Result};
use mw_network::authority::AuthorityService;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEFAULT_KEEP: usize = 12;

/// 每隔多久备份一次、保留几份。
pub(super) struct Schedule {
    every: Duration,
    keep: usize,
}

/// 提取 `--backup-every MINUTES` 与 `--backup-keep N`，其余参数保持原有顺序。
pub(super) fn extract(options: &[String]) -> Result<(Option<Schedule>, Vec<String>)> {
    let (mut every, mut keep) = (None, None);
    let mut rest = Vec::with_capacity(options.len());
    let mut it = options.iter();
    while let Some(arg) = it.next() {
        let slot = match arg.as_str() {
            "--backup-every" => &mut every,
            "--backup-keep" => &mut keep,
            _ => {
                rest.push(arg.clone());
                continue;
            }
        };
        ensure!(slot.is_none(), "duplicate {arg}");
        let value: u32 = it.next().context(USAGE)?.parse().context(USAGE)?;
        ensure!(value > 0, "{arg} must be positive");
        *slot = Some(value);
    }
    ensure!(
        every.is_some() || keep.is_none(),
        "--backup-keep needs --backup-every"
    );
    let schedule = every.map(|minutes| Schedule {
        every: Duration::from_secs(u64::from(minutes) * 60),
        keep: keep.map_or(DEFAULT_KEEP, |n| n as usize),
    });
    Ok((schedule, rest))
}

impl Schedule {
    /// 启动定时任务。单次失败只记日志，服务继续运行，下一轮再试。
    pub(super) fn spawn(
        self,
        authority: Arc<AuthorityService>,
        world: &Path,
    ) -> tokio::task::JoinHandle<()> {
        let world = world.to_path_buf();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(self.every).await;
                let (authority, world, keep) = (authority.clone(), world.clone(), self.keep);
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                let done =
                    tokio::task::spawn_blocking(move || authority.backup(&world, stamp, keep))
                        .await;
                match done {
                    Ok(Ok(name)) => eprintln!("备份完成：{name}"),
                    Ok(Err(e)) => eprintln!("备份失败：{e:#}"),
                    Err(e) => eprintln!("备份任务中断：{e}"),
                }
            }
        })
    }
}
