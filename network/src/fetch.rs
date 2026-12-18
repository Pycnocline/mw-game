//! 使用本地方块表和独立的票据文件读取场景。凭据不出现在参数值或输出中。
use crate::{host, Mode, Trust, USAGE};
use anyhow::{bail, ensure, Context, Result};
use mw_network::sync::Client;
use mw_session::OpId;
use mw_world::{ChunkPos, AIR};
use std::{fs, net::SocketAddr};

pub(super) async fn scene(
    addr: SocketAddr,
    mode: Mode,
    trust: Trust,
    args: &[String; 8],
) -> Result<()> {
    let [table, names, ticket, file, op, x, y, z] = args;
    if table != "--table" || ticket != "--ticket" {
        bail!("{USAGE}");
    }
    let bytes = fs::read(file)?;
    let key = bytes.try_into().ok().context("ticket must be 32 bytes")?;
    let op = OpId(op.parse()?);
    ensure!(op.0 > 0, "invalid operation");
    let pos = ChunkPos::new(x.parse()?, y.parse()?, z.parse()?);
    let blocks = host::registry(fs::read_to_string(names)?.lines())?;
    let (path, how, view) = Client::new(addr, trust, key)
        .fetch(mode, op, pos, None, &blocks)
        .await?;
    let scene = view.scene();
    let count = scene.chunk.iter().filter(|(_, id)| *id != AIR).count();
    println!(
        "SCENE {path:?} {how:?} revision={} blocks={count} entities={}",
        scene.revision,
        scene.entities.len()
    );
    Ok(())
}
