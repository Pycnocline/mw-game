//! 无界面实时权威服务端（`live`）与无图形测试客户端（`place`）命令行入口。

use crate::{diag, host_cli::Access, USAGE};
use anyhow::{bail, ensure, Context, Result};
use mw_network::{
    authority::{AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient},
    identity::Identity,
    save_read::PublishOptions,
    trust::Trust,
    Limits, Mode, Server,
};
use mw_runtime::ThreadMode;
use mw_session::OpId;
use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 从参数列表中提取可选的 `--stop-file PATH`，其余参数保持原有顺序。
pub(super) fn extract_stop_file(options: &[String]) -> Result<(Option<PathBuf>, Vec<String>)> {
    let mut stop_file = None;
    let mut rest = Vec::with_capacity(options.len());
    let mut i = 0;
    while i < options.len() {
        if options[i] == "--stop-file" {
            let path = options.get(i + 1).context(USAGE)?;
            ensure!(!path.is_empty(), "empty --stop-file path");
            ensure!(stop_file.is_none(), "duplicate --stop-file");
            stop_file = Some(PathBuf::from(path));
            i += 2;
        } else {
            rest.push(options[i].clone());
            i += 1;
        }
    }
    Ok((stop_file, rest))
}

/// 等待跨平台优雅停机信号：Ctrl+C、Unix `SIGTERM` 或 `--stop-file` 出现。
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
        let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .context("register SIGTERM handler")?;
        tokio::select! {
            res = tokio::signal::ctrl_c() => {
                res?;
                Ok("ctrl_c")
            }
            _ = sigterm.recv() => Ok("sigterm"),
            _ = poll_stop => Ok("stop_file"),
        }
    }
    #[cfg(not(unix))]
    {
        tokio::select! {
            res = tokio::signal::ctrl_c() => {
                res?;
                Ok("ctrl_c")
            }
            _ = poll_stop => Ok("stop_file"),
        }
    }
}

pub(super) async fn serve_live(
    addr: SocketAddr,
    mode: Mode,
    options: &[String],
    open: Option<Access<'_>>,
) -> Result<()> {
    let diag = diag::init();
    let (limits, options) = Limits::take_flags(options).map_err(anyhow::Error::msg)?;
    let (stop_file, stripped) = extract_stop_file(&options)?;
    let (web, stripped) = crate::web_cli::extract(&stripped)?;
    let (backups, stripped) = crate::backup_cli::extract(&stripped)?;
    let mut publish = PublishOptions::default();
    let mut thread_auto = false;
    let mut missing_pack_policy = None;
    let mut sim_threads: Option<usize> = None;
    let mut chunk_threads: Option<usize> = None;
    let mut rest = stripped.as_slice();
    while let [head @ .., flag, value] = rest {
        match flag.as_str() {
            "--disable" => {
                publish.disable_module(value.clone());
                rest = head;
            }
            "--missing-packs" => {
                ensure!(missing_pack_policy.is_none(), "duplicate --missing-packs");
                missing_pack_policy = Some(match value.as_str() {
                    "refuse" => mw_runtime::MissingPackPolicy::Refuse,
                    "keep-dormant" => mw_runtime::MissingPackPolicy::KeepDormant,
                    _ => bail!("--missing-packs 仅支持 refuse 或 keep-dormant"),
                });
                rest = head;
            }
            "--threads" if value == "auto" => {
                thread_auto = true;
                rest = head;
            }
            "--sim-threads" => {
                sim_threads = Some(value.parse().context("invalid --sim-threads")?);
                rest = head;
            }
            "--chunk-threads" => {
                chunk_threads = Some(value.parse().context("invalid --chunk-threads")?);
                rest = head;
            }
            _ => break,
        }
    }
    let thread_mode = if sim_threads.is_some() || chunk_threads.is_some() {
        ensure!(
            !thread_auto,
            "--threads auto cannot be combined with manual thread counts"
        );
        Some(ThreadMode::Manual {
            sim: sim_threads.unwrap_or(1).max(1),
            chunks: chunk_threads.unwrap_or(1).max(1),
        })
    } else if thread_auto {
        Some(ThreadMode::Auto)
    } else {
        None
    };
    let (id_opts, world_dir, access) = match rest {
        [opts @ .., world, dir, flag, file] if world == "--world" && flag == "--access" => {
            (opts, Path::new(dir), Access::File(Path::new(file)))
        }
        [opts @ .., world, dir] if world == "--world" && open.is_some() => {
            (opts, Path::new(dir), open.context(USAGE)?)
        }
        _ => bail!("{USAGE}"),
    };
    let identity = match id_opts {
        [dir] if !dir.starts_with('-') => Identity::load_or_create(Path::new(dir))?,
        [flag, cert, key] if flag == "--cert" => {
            Identity::from_pem(Path::new(cert), Path::new(key))?
        }
        _ => bail!("{USAGE}"),
    };
    let (revision, grants) = match access {
        Access::File(file) => AuthorityGrants::from_access_file(file)?,
        Access::Accounts(open) => (1, open.grants(world_dir)?),
    };
    let mut cfg = AuthorityConfig::from_saved(world_dir, grants);
    cfg.initial_revision = revision;
    cfg.publish = publish;
    cfg.thread_mode = thread_mode;
    if let Some(policy) = missing_pack_policy {
        cfg.missing_pack_policy = policy;
    }
    cfg.wildlife = Default::default();
    cfg.web = web.map(|w| w.setup(world_dir)).transpose()?;
    let authority = AuthorityService::open(cfg)?;
    if !authority.dormant_packs().is_empty() {
        eprintln!(
            "存档中的以下玩法包已休眠：{}",
            authority.dormant_packs().join(", ")
        );
    }
    let ticker = authority.spawn_ticker(Duration::from_millis(50));
    let backup_task = backups.map(|b| b.spawn(authority.clone(), world_dir));
    let server = Server::bind(addr, mode, &identity)
        .await?
        .with_limits(limits)?
        .with_authority(authority.clone());
    let shutdown = server.shutdown_handle();
    let limits = server.limiter().limits().clone();
    let drain_limit = limits.shutdown_linger + limits.shutdown_grace + Duration::from_secs(2);
    let local = server.local_addr();
    let pin = identity.fingerprint();
    if let Some(web) = authority.web_addr() {
        println!("WEB {web}");
    }
    let b = authority.thread_budget();
    diag::log_info(&diag, &format!("live startup mode={mode:?}"));
    diag::log_info(&diag, &format!("live ready addr={local} spki={pin}"));
    println!(
        "READY {local} {mode:?} SPKI-SHA256 {pin} THREADS {}/{}/{}",
        b.sim, b.chunks, b.reserved
    );
    std::io::stdout().flush()?;
    let run_res = {
        let mut run = std::pin::pin!(server.run());
        tokio::select! {
            result = &mut run => {
                diag::log_info(&diag, "live server exited");
                result
            }
            reason = wait_shutdown(stop_file.as_deref()) => {
                let signal_err = match reason {
                    Ok(reason) => {
                        diag::log_info(&diag, &format!("live shutdown reason={reason}"));
                        None
                    }
                    Err(err) => {
                        diag::log_info(&diag, &format!("live shutdown signal error={err:#}"));
                        Some(err)
                    }
                };
                shutdown.trigger();
                let drained = match tokio::time::timeout(drain_limit, &mut run).await {
                    Ok(result) => {
                        diag::log_info(&diag, "live server drained");
                        result
                    }
                    Err(_) => {
                        diag::log_info(&diag, "live server shutdown timed out");
                        Ok(())
                    }
                };
                signal_err.map_or(drained, Err)
            }
        }
    };
    ticker.abort();
    if let Some(task) = backup_task {
        task.abort();
    }
    authority.save_at_boundary(world_dir)?;
    diag::log_info(&diag, "live boundary save completed");
    run_res
}

pub(super) async fn place_block(
    addr: SocketAddr,
    mode: Mode,
    trust: Trust,
    args: &[String; 7],
) -> Result<()> {
    let [ticket_flag, ticket_file, op, x, y, z, block] = args;
    if ticket_flag != "--ticket" {
        bail!("{USAGE}");
    }
    let bytes = std::fs::read(ticket_file)?;
    let key = bytes.try_into().ok().context("ticket must be 32 bytes")?;
    let op = OpId(op.parse()?);
    ensure!(op.0 > 0, "invalid operation");
    let pos = [x.parse()?, y.parse()?, z.parse()?];
    let cmd = AuthorityCommand::PlaceBlock {
        pos,
        block: block.clone(),
    };
    let (transport, receipt) = LiveClient::new(addr, trust, key)
        .submit_command(mode, op, &cmd)
        .await?;
    println!(
        "PLACED {transport:?} rev={} placements={} chunk={},{},{}",
        receipt.revision, receipt.placements, receipt.chunk.x, receipt.chunk.y, receipt.chunk.z
    );
    Ok(())
}

/// 以服务端斜杠命令通道提交一行命令，例如 `/give stone 4`。
pub(super) async fn server_command(
    addr: SocketAddr,
    mode: Mode,
    trust: Trust,
    args: &[String; 4],
) -> Result<()> {
    let [ticket_flag, ticket_file, op, line] = args;
    if ticket_flag != "--ticket" {
        bail!("{USAGE}");
    }
    let bytes = std::fs::read(ticket_file)?;
    let key = bytes.try_into().ok().context("ticket must be 32 bytes")?;
    let op = OpId(op.parse()?);
    ensure!(op.0 > 0, "invalid operation");
    let (transport, receipt) = LiveClient::new(addr, trust, key)
        .submit_server_command(mode, op, line)
        .await?;
    println!(
        "COMMAND {transport:?} outcome={:?} rev={} message={}",
        receipt.outcome, receipt.revision, receipt.message
    );
    Ok(())
}
