//! Two viewers of one camera share one encoding; unlisted cameras stay shut.

use mw_camera::{Facing, Frame, Scene, Volume};
use mw_console_gateway::{
    serve_with, AlertKind, CameraAlert, CameraHub, CameraInfo, CameraProvider, FileSource, Gateway,
    ServeConfig, Services,
};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct One;

impl CameraProvider for One {
    fn cameras(&self, account: u64) -> Vec<CameraInfo> {
        (account == 7)
            .then(|| CameraInfo {
                id: "a".into(),
                name: "东门".into(),
                pos: [0, 0, 0],
                powered: true,
            })
            .into_iter()
            .collect()
    }
    fn alerts(&self, account: u64, after: u64) -> Vec<CameraAlert> {
        let alert = CameraAlert {
            seq: 1,
            kind: AlertKind::Removed,
            id: "a".into(),
            name: "gate".into(),
            pos: [0, 0, 0],
            game_ms: 40,
            frame: Arc::new(vec![1, 2, 3]),
        };
        (account == 7 && after < alert.seq)
            .then_some(alert)
            .into_iter()
            .collect()
    }
    fn block_names(&self) -> Vec<String> {
        vec!["base:air".into(), "base:stone".into()]
    }
}

struct Server {
    addr: std::net::SocketAddr,
    gateway: Arc<Gateway>,
    hub: Arc<CameraHub>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn start() -> Server {
    let gateway = Arc::new(Gateway::open(None).unwrap());
    let hub = Arc::new(CameraHub::new(Arc::new(One)));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let services = Arc::new(Services {
        orders: None,
        view: Arc::new(FileSource::new("missing.json")),
        map: None,
        commands: None,
        cameras: Some(hub.clone()),
    });
    let g = gateway.clone();
    std::thread::spawn(move || serve_with(listener, g, services, ServeConfig::default()));
    Server { addr, gateway, hub }
}

fn token(s: &Server, account: u64) -> String {
    let code = s.gateway.issue_code(account, now()).unwrap();
    s.gateway.pair(&code, "t", now()).unwrap().token
}

/// Opens a camera socket and returns it after the handshake response.
fn watch(s: &Server, token: &str, camera: &str) -> TcpStream {
    open(s, &format!(r#"{{"token":"{token}","camera":"{camera}"}}"#))
}

/// Opens a socket and sends `body` as its first message.
fn open(s: &Server, body: &str) -> TcpStream {
    let mut c = TcpStream::connect(s.addr).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(
        c,
        "GET /ws HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
    .unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut b = [0];
        c.read_exact(&mut b).unwrap();
        head.push(b[0]);
    }
    assert!(body.len() < 126);
    let mut f = vec![0x81, 0x80 | body.len() as u8, 0, 0, 0, 0];
    f.extend(body.bytes());
    c.write_all(&f).unwrap();
    c
}

fn message(c: &mut TcpStream) -> (u8, Vec<u8>) {
    let mut h = [0; 2];
    c.read_exact(&mut h).unwrap();
    let n = match h[1] {
        126 => {
            let mut b = [0; 2];
            c.read_exact(&mut b).unwrap();
            usize::from(u16::from_be_bytes(b))
        }
        n => usize::from(n),
    };
    let mut body = vec![0; n];
    c.read_exact(&mut body).unwrap();
    (h[0] & 15, body)
}

fn publish(hub: &CameraHub, game_ms: u64, block: u16) {
    let volume = Volume::new([0, 0, 0], Facing::East, 8);
    hub.update("a", game_ms, volume, |_| block, |_| true, Scene::default());
}

fn wait_watched(hub: &CameraHub) {
    for _ in 0..500 {
        if !hub.watched().is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("viewer never joined");
}

#[test]
fn viewers_share_one_encoding_and_get_binary_frames() {
    let s = start();
    let mut a = watch(&s, &token(&s, 7), "a");
    let mut b = watch(&s, &token(&s, 7), "a");
    wait_watched(&s.hub);
    std::thread::sleep(Duration::from_millis(200));
    assert!(s.hub.due("a", 0));
    publish(&s.hub, 0, 1);
    let (first_a, first_b) = (message(&mut a), message(&mut b));
    assert_eq!(first_a, first_b);
    assert_eq!(first_a.0, 2, "二进制帧");
    assert!(Frame::decode(&first_a.1).unwrap().view.is_some());
    publish(&s.hub, 500, 0);
    assert_eq!(message(&mut a), message(&mut b));
    assert_eq!(s.hub.encodes(), 2, "两个观众，每帧只编码一次");
    s.hub.dark("a", 500);
    assert!(Frame::decode(&message(&mut a).1).unwrap().view.is_none());
    drop((a, b));
}

#[test]
fn an_unlisted_camera_is_refused() {
    let s = start();
    for (account, camera) in [(8, "a"), (7, "b")] {
        let mut c = watch(&s, &token(&s, account), camera);
        let (kind, body) = message(&mut c);
        assert_eq!(kind, 1);
        assert!(String::from_utf8(body).unwrap().contains("no-camera"));
    }
    assert!(s.hub.watched().is_empty());
}

#[test]
fn alerts_are_pushed_with_their_picture_exactly_once() {
    let s = start();
    let body = format!(r#"{{"token":"{}","alerts":true}}"#, token(&s, 7));
    let mut c = open(&s, &body);
    let (kind, text) = message(&mut c);
    let text = String::from_utf8(text).unwrap();
    assert_eq!(kind, 1);
    assert!(text.contains(r#""kind":"removed""#) && text.contains("gate"));
    assert_eq!(message(&mut c), (2, vec![1, 2, 3]));
    c.set_read_timeout(Some(Duration::from_millis(600)))
        .unwrap();
    assert!(c.read_exact(&mut [0u8; 1]).is_err(), "同一条告警不重发");
}
