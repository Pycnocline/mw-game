//! 无界面实时权威服务端（`live`）与无图形测试客户端（`place`）命令行入口。

use crate::USAGE;
use anyhow::{bail, ensure, Context, Result};
use mw_network::{
    authority::{AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient},
    identity::Identity,
    save_read::PublishOptions,
    trust::Trust,
    Mode, Server,
};
use mw_session::OpId;
use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

pub(super) async fn serve_live(addr: SocketAddr, mode: Mode, options: &[String]) -> Result<()> {
    let mut publish = PublishOptions::default();
    let mut rest = options;
    while let [head @ .., flag, module] = rest {
        if flag == "--disable" {
            publish.disable_module(module.clone());
            rest = head;
        } else {
            break;
        }
    }
    let (id_opts, world_dir, access_file) = match rest {
        [opts @ .., world, dir, access, file] if world == "--world" && access == "--access" => {
            (opts, Path::new(dir), Path::new(file))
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
    let (revision, grants) = AuthorityGrants::from_access_file(access_file)?;
    let cfg = AuthorityConfig {
        save_dir: world_dir.to_path_buf(),
        grants,
        initial_revision: revision,
        tick_ms: 50,
        publish,
    };
    let authority = AuthorityService::open(cfg)?;
    let ticker = authority.spawn_ticker(Duration::from_millis(50));
    let server = Server::bind(addr, mode, &identity)
        .await?
        .with_authority(authority.clone());
    println!(
        "READY {} {mode:?} SPKI-SHA256 {}",
        server.local_addr(),
        identity.fingerprint()
    );
    std::io::stdout().flush()?;
    let run_res = tokio::select! {
        result = server.run() => result,
        signal = tokio::signal::ctrl_c() => Ok(signal?),
    };
    ticker.abort();
    authority.save_at_boundary(world_dir)?;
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
