//! 网页控制台网关接进实时权威服务：配对、取地图瓦片、迷雾随重启保留。无显卡即可运行。

#[allow(dead_code)]
mod support;
use anyhow::{ensure, Result};
use mw_maptile::Tile;
use mw_network::{
    authority::{
        hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
        PlayerMove,
    },
    identity::Identity,
    trust::Trust,
    web::WebSetup,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::{create_save, POS, TICKET};

fn grants(with_web: bool) -> Result<AuthorityGrants> {
    let mut g = AuthorityGrants::new();
    g.grant(hash_ticket(&TICKET), PlayerId(7), 3, POS)?;
    if with_web {
        g.grant_commands(PlayerId(7), [CommandPerm::Web]);
    }
    Ok(g)
}

fn open(save: &Path, with_web: bool) -> Result<Arc<AuthorityService>> {
    let mut cfg = AuthorityConfig::new(save, grants(with_web)?);
    cfg.web = Some(WebSetup::new("127.0.0.1:0".parse()?, false, save).map_err(anyhow::Error::msg)?);
    AuthorityService::open(cfg)
}

fn http(addr: SocketAddr, req: &str) -> (String, Vec<u8>) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(req.as_bytes()).unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    let at = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    (
        String::from_utf8_lossy(&out[..at]).into_owned(),
        out[at + 4..].to_vec(),
    )
}

fn pair(addr: SocketAddr, code: &str) -> String {
    let body = format!(r#"{{"code":"{code}"}}"#);
    let (_, b) = http(
        addr,
        &format!(
            "POST /api/pair HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    let v: serde_json::Value = serde_json::from_slice(&b).unwrap();
    v["token"].as_str().unwrap().to_owned()
}

fn tile(addr: SocketAddr, token: &str) -> Tile {
    let (h, b) = http(
        addr,
        &format!(
            "GET /api/map/overworld/tile/0/0/0 HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\n\r\n"
        ),
    );
    assert!(h.starts_with("HTTP/1.1 200"), "{h}");
    Tile::decode(&b).unwrap()
}

/// 推进权威世界，直到 `done` 成立。
async fn run_until(auth: &Arc<AuthorityService>, mut done: impl FnMut() -> bool) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        let a = auth.clone();
        tokio::task::spawn_blocking(move || a.tick()).await??;
        if done() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    ensure!(false, "等待超时");
    Ok(())
}

fn code_of(message: &str) -> String {
    message.split_whitespace().nth(3).unwrap().to_owned()
}

#[tokio::test]
async fn pair_tile_and_fog_survive_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save = home.path().join("save");
    create_save(&save)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    // 第一次开服：玩家入场、配对、取到非空瓦片。
    let auth = open(&save, true)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());
    let client = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), TICKET);
    let (_, spawn) = client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let moved = PlayerMove {
        lease: spawn.lease,
        sequence: 1,
        pose: Some(spawn.pose),
    };
    client.update_presence(Mode::Tcp, moved).await?;
    let (_, receipt) = client
        .submit_server_command(Mode::Tcp, OpId(1), "/webpair")
        .await?;
    let web = auth.web_addr().unwrap();
    assert!(web.ip().is_loopback());
    let token = pair(web, &code_of(&receipt.message));
    // 没令牌看不了。
    assert!(http(web, "GET /api/map/dims HTTP/1.1\r\nHost: x\r\n\r\n")
        .0
        .starts_with("HTTP/1.1 401"));
    run_until(&auth, || tile(web, &token).color.iter().any(|&c| c != 0)).await?;
    auth.save_at_boundary(&save)?;
    handle.abort();
    drop(auth);
    tokio::time::sleep(Duration::from_millis(200)).await;
    ensure!(save.join("web/fog.bin").exists(), "迷雾存档域没有写出");

    // 重启后玩家没有再入场：迷雾仍在，瓦片仍非空。
    let auth = open(&save, true)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());
    let client = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), TICKET);
    let (_, receipt) = client
        .submit_server_command(Mode::Tcp, OpId(2), "/webpair")
        .await?;
    let web = auth.web_addr().unwrap();
    let token = pair(web, &code_of(&receipt.message));
    assert!(tile(web, &token).color.iter().any(|&c| c != 0));
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn webpair_needs_permission_and_exposed_bind_needs_flag() -> Result<()> {
    assert!(WebSetup::new("0.0.0.0:9000".parse()?, false, Path::new("x")).is_err());
    assert!(WebSetup::new("0.0.0.0:9000".parse()?, true, Path::new("x")).is_ok());
    let home = tempfile::tempdir()?;
    let save = home.path().join("save");
    create_save(&save)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let auth = open(&save, false)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());
    let client = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), TICKET);
    assert!(client
        .submit_server_command(Mode::Tcp, OpId(1), "/webpair")
        .await
        .is_err());
    handle.abort();
    // 默认不开网页控制台。
    let plain = AuthorityService::open(AuthorityConfig::new(&save, grants(true)?))?;
    assert!(plain.web_addr().is_none());
    Ok(())
}
