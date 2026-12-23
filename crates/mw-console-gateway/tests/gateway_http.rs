use mw_console_gateway::{serve, FileSource, Gateway, ServeConfig};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

fn start(views: &str) -> (String, std::net::SocketAddr, std::path::PathBuf) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("mw-views-{}-{n}.json", std::process::id()));
    std::fs::write(&path, views).unwrap();
    let gw = Arc::new(Gateway::open(None).unwrap());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let code = gw.issue_code(9, now).unwrap();
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let src = Arc::new(FileSource::new(&path));
    std::thread::spawn(move || {
        serve(
            l,
            gw,
            src,
            ServeConfig {
                max_connections: 8,
                poll_ms: 50,
            },
        )
    });
    (code, addr, path)
}

fn http(addr: std::net::SocketAddr, req: &str) -> String {
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(req.as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn body(r: &str) -> &str {
    r.split("\r\n\r\n").nth(1).unwrap()
}

fn post(addr: std::net::SocketAddr, path: &str, json: &str) -> String {
    http(
        addr,
        &format!(
            "POST {path} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{json}",
            json.len()
        ),
    )
}

#[test]
fn pair_overview_and_logout() {
    let (code, addr, path) = start(r#"{"version":3,"territories":[]}"#);
    assert!(http(addr, "GET /api/overview HTTP/1.1\r\nHost: x\r\n\r\n").starts_with("HTTP/1.1 401"));
    assert!(post(addr, "/api/pair", r#"{"code":"AAAAAAAA"}"#).starts_with("HTTP/1.1 401"));
    let r = post(
        addr,
        "/api/pair",
        &format!(r#"{{"code":"{code}","name":"t"}}"#),
    );
    let v: serde_json::Value = serde_json::from_str(body(&r)).unwrap();
    let token = v["token"].as_str().unwrap().to_string();
    let get = |p: &str| {
        http(
            addr,
            &format!("GET {p} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\n\r\n"),
        )
    };
    assert_eq!(
        body(&get("/api/overview")),
        r#"{"territories":[],"version":3}"#
    );
    // 网页没有写接口
    assert!(post(addr, "/api/command", "{}").starts_with("HTTP/1.1 404"));
    let out = http(addr, &format!("POST /api/logout HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nContent-Length: 0\r\n\r\n"));
    assert!(out.starts_with("HTTP/1.1 200"));
    assert!(get("/api/overview").starts_with("HTTP/1.1 401"));
    let _ = std::fs::remove_file(path);
}

fn read_text_frame(s: &mut TcpStream) -> String {
    let mut h = [0u8; 2];
    s.read_exact(&mut h).unwrap();
    let len = match h[1] {
        126 => {
            let mut b = [0u8; 2];
            s.read_exact(&mut b).unwrap();
            u16::from_be_bytes(b) as usize
        }
        n => n as usize,
    };
    let mut buf = vec![0; len];
    s.read_exact(&mut buf).unwrap();
    String::from_utf8(buf).unwrap()
}

#[test]
fn websocket_pushes_new_versions() {
    let (code, addr, path) = start(r#"{"version":1}"#);
    let r = post(addr, "/api/pair", &format!(r#"{{"code":"{code}"}}"#));
    let token = serde_json::from_str::<serde_json::Value>(body(&r)).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(
        b"GET /ws HTTP/1.1\r\nHost: x\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
    )
    .unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut b = [0u8; 1];
        s.read_exact(&mut b).unwrap();
        head.push(b[0]);
    }
    assert!(String::from_utf8_lossy(&head).contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));
    let msg = format!(r#"{{"token":"{token}"}}"#);
    let mask = [1u8, 2, 3, 4];
    let mut frame = vec![0x81, 0x80 | msg.len() as u8];
    frame.extend_from_slice(&mask);
    frame.extend(msg.bytes().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    s.write_all(&frame).unwrap();
    let first: serde_json::Value = serde_json::from_str(&read_text_frame(&mut s)).unwrap();
    assert_eq!(first["version"], 1);
    std::fs::write(&path, r#"{"version":2}"#).unwrap();
    let second: serde_json::Value = serde_json::from_str(&read_text_frame(&mut s)).unwrap();
    assert_eq!(second["version"], 2);
    let _ = std::fs::remove_file(path);
}

#[test]
fn serve_until_returns_after_stop_and_frees_the_port() {
    use mw_console_gateway::{serve_until, Services};
    use std::sync::atomic::{AtomicBool, Ordering};
    let (_, addr, path) = start(r#"{"version":1}"#);
    let _ = addr;
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let svc = Arc::new(Services {
        orders: None,
        view: Arc::new(FileSource::new(&path)),
        map: None,
        commands: None,
        cameras: None,
    });
    let gw = Arc::new(Gateway::open(None).unwrap());
    let s2 = stop.clone();
    let t = std::thread::spawn(move || serve_until(l, gw, svc, ServeConfig::default(), s2));
    assert!(http(
        format!("127.0.0.1:{port}").parse().unwrap(),
        "GET /api/mode HTTP/1.1\r\nHost: x\r\n\r\n"
    )
    .starts_with("HTTP/1.1 200"));
    stop.store(true, Ordering::Relaxed);
    t.join().unwrap().unwrap();
    assert!(
        TcpListener::bind(("127.0.0.1", port)).is_ok(),
        "port is free again"
    );
    let _ = std::fs::remove_file(path);
}
