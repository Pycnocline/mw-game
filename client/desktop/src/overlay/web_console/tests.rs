//! 本机网关接到真实体素世界：游戏线程发布地表列，浏览器经 HTTP 取到非空瓦片。

use super::*;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use std::io::{Read, Write};
use std::net::TcpStream;

fn http(addr: std::net::SocketAddr, head: &str, body: &str) -> (String, Vec<u8>) {
    let mut s = TcpStream::connect(addr).unwrap();
    write!(
        s,
        "{head}\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    let at = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    (
        String::from_utf8_lossy(&out[..at]).into_owned(),
        out[at + 4..].to_vec(),
    )
}

#[test]
fn real_world_columns_reach_the_browser_as_tiles() {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(7, cfg).unwrap();
    let mut web = WebConsole::start(0, None).unwrap();
    let t0 = Instant::now();
    while web.store.is_empty() && t0.elapsed() < Duration::from_secs(20) {
        game.frame(&FrameInput::default(), 1. / 60.);
        web.last_tick = Instant::now() - TICK_EVERY;
        web.tick(&game, &PlayerView::new(1, "base-overworld", false));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!web.store.is_empty(), "loaded chunks were published");
    // 再多发布几轮，让玩家脚下的区块列也进来。
    for _ in 0..40 {
        game.frame(&FrameInput::default(), 1. / 60.);
        web.last_tick = Instant::now() - TICK_EVERY;
        web.tick(&game, &PlayerView::new(1, "base-overworld", false));
    }
    let code = web.pair_code().unwrap();
    let body = format!(r#"{{"code":"{code}","name":"test"}}"#);
    let (head, json) = http(web.addr, "POST /api/pair HTTP/1.1", &body);
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let token = serde_json::from_slice::<Value>(&json).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let p = game.player().body.pos;
    let (tx, tz) = (
        (p.x.floor() as i32).div_euclid(64),
        (p.z.floor() as i32).div_euclid(64),
    );
    let get =
        format!("GET /api/map/{DIM}/tile/0/{tx}/{tz} HTTP/1.1\r\nAuthorization: Bearer {token}");
    let (head, bytes) = http(web.addr, &get, "");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(&bytes[..2], b"MT");
    assert!(
        bytes.len() > 100,
        "tile holds terrain, got {} bytes",
        bytes.len()
    );
    let port = web.addr.port();
    drop(web);
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok(),
        "leaving the game frees the port"
    );
}

#[test]
fn explored_ground_survives_leaving_and_reopening_the_world() {
    let dir = std::env::temp_dir().join(format!("mw-web-map-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(7, cfg).unwrap();
    let mut web = WebConsole::start(0, Some(dir.clone())).unwrap();
    let t0 = Instant::now();
    while web.store.is_empty() && t0.elapsed() < Duration::from_secs(20) {
        game.frame(&FrameInput::default(), 1. / 60.);
        web.last_tick = Instant::now() - TICK_EVERY;
        web.tick(&game, &PlayerView::new(1, "base-overworld", false));
        std::thread::sleep(Duration::from_millis(5));
    }
    let seen = web.store.explored();
    assert!(!seen.is_empty());
    drop(web);
    let again = WebConsole::start(0, Some(dir.clone())).unwrap();
    assert_eq!(
        again.store.explored(),
        seen,
        "the map remembers what was explored"
    );
    drop(again);
    std::fs::write(dir.join("web_map.bin"), b"garbage").unwrap();
    let blank = WebConsole::start(0, Some(dir.clone())).unwrap();
    assert!(
        blank.store.is_empty(),
        "a corrupt file starts blank instead of failing"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn claims_layer_returns_block_coords_and_removes_unclaimed() {
    let web = WebConsole::start(0, None).unwrap();
    let code = web.pair_code().unwrap();
    let (_, json) = http(
        web.addr,
        "POST /api/pair HTTP/1.1",
        &format!(r#"{{"code":"{code}","name":"test"}}"#),
    );
    let token = serde_json::from_slice::<Value>(&json).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let fetch = || {
        let req =
            format!("GET /api/map/{DIM}/layer/claims HTTP/1.1\r\nAuthorization: Bearer {token}");
        let (head, body) = http(web.addr, &req, "");
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        serde_json::from_slice::<Value>(&body).unwrap()["markers"].clone()
    };
    assert_eq!(fetch(), json!([]));
    web.set_claims(vec![(-16, 32, 16, 16, "北岸".into())]);
    assert_eq!(
        fetch(),
        json!([{"x": -16, "z": 32, "w": 16, "h": 16, "name": "北岸"}])
    );
    web.set_claims(Vec::new());
    assert_eq!(fetch(), json!([]));
}
