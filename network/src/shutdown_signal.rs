//! 优雅停机信号：Ctrl+C、关掉终端窗口、Unix `SIGTERM` 或 `--stop-file` 出现。

use anyhow::{Context, Result};
use std::path::Path;
use std::time::Duration;

/// 等到任一停机信号，返回它的名字。
pub(super) async fn wait_shutdown(stop_file: Option<&Path>) -> Result<&'static str> {
    let poll_stop = async move {
        match stop_file {
            Some(path) => {
                let mut interval = tokio::time::interval(Duration::from_millis(50));
                loop {
                    interval.tick().await;
                    if matches!(path.try_exists(), Ok(true)) {
                        break;
                    }
                }
            }
            None => std::future::pending::<()>().await,
        }
    };
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = signal(SignalKind::terminate()).context("register SIGTERM handler")?;
        let mut hangup = signal(SignalKind::hangup()).context("register SIGHUP handler")?;
        tokio::select! {
            res = tokio::signal::ctrl_c() => {
                res?;
                Ok("ctrl_c")
            }
            _ = term.recv() => Ok("sigterm"),
            _ = hangup.recv() => Ok("sighup"),
            _ = poll_stop => Ok("stop_file"),
        }
    }
    #[cfg(windows)]
    {
        let mut close = tokio::signal::windows::ctrl_close().context("register close handler")?;
        tokio::select! {
            res = tokio::signal::ctrl_c() => {
                res?;
                Ok("ctrl_c")
            }
            _ = close.recv() => Ok("window_closed"),
            _ = poll_stop => Ok("stop_file"),
        }
    }
}
