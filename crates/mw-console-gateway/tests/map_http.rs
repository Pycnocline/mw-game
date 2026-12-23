use mw_console_gateway::{
    serve_with, FileSource, Gateway, MapProvider, MapService, ServeConfig, Services,
};
use mw_map::Column;
use mw_maptile::{FogMap, Tile};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

struct World(Mutex<i32>);
impl MapProvider for World {
    fn dimensions(&self) -> Vec<String> {
        vec!["overworld".into()]
    }
    fn column(&self, _: &str, x: i32, z: i32) -> Option<Column> {
        (0..64).contains(&x).then_some(Column {
            height: *self.0.lock().unwrap() + z / 8,
            color: [96, 148, 64],
            water: 0,
        })
    }
    fn fog(&self, account: u64, _: &str) -> Option<FogMap> {
        // account 9 has explored the first chunk only
        (account == 9).then(|| {
            let mut f = FogMap::new();
            f.explore(0, 0);
            f
        })
    }
    fn layer(&self, _: u64, _: &str, kind: &str) -> Option<serde_json::Value> {
        (kind == "waypoints").then(|| serde_json::json!([{"x": 3, "z": 4, "name": "home"}]))
    }
}

fn start() -> (SocketAddr, String, Arc<World>, Arc<MapService>) {
    let views = std::env::temp_dir().join(format!("mw-map-views-{}.json", std::process::id()));
    std::fs::write(&views, r#"{"version":1}"#).unwrap();
    let gw = Arc::new(Gateway::open(None).unwrap());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let code = gw.issue_code(9, now).unwrap();
    let world = Arc::new(World(Mutex::new(60)));
    let map = Arc::new(MapService::new(world.clone(), 100));
    let svc = Arc::new(Services {
        orders: None,
        view: Arc::new(FileSource::new(views)),
        map: Some(map.clone()),
        commands: None,
        cameras: None,
    });
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        serve_with(
            l,
            gw,
            svc,
            ServeConfig {
                max_connections: 8,
                poll_ms: 50,
            },
        )
    });
    let body = format!(r#"{{"code":"{code}"}}"#);
    let r = raw(
        addr,
        &format!(
            "POST /api/pair HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    let json = String::from_utf8_lossy(&r)
        .split("\r\n\r\n")
        .nth(1)
        .unwrap()
        .to_string();
    let token = serde_json::from_str::<serde_json::Value>(&json).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();
    (addr, token, world, map)
}

fn raw(addr: SocketAddr, req: &str) -> Vec<u8> {
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(req.as_bytes()).unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    out
}

fn get(addr: SocketAddr, token: &str, path: &str, extra: &str) -> (String, Vec<u8>) {
    let r = raw(
        addr,
        &format!("GET {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\n{extra}\r\n"),
    );
    let at = r.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    (
        String::from_utf8_lossy(&r[..at]).to_string(),
        r[at + 4..].to_vec(),
    )
}

#[test]
fn tiles_etag_fog_and_layers() {
    let (addr, token, world, map) = start();
    assert!(
        String::from_utf8_lossy(&raw(addr, "GET /api/map/dims HTTP/1.1\r\nHost: x\r\n\r\n"))
            .starts_with("HTTP/1.1 401")
    );
    let (h, b) = get(addr, &token, "/api/map/dims", "");
    assert!(h.starts_with("HTTP/1.1 200") && String::from_utf8_lossy(&b).contains("overworld"));
    let (h, bytes) = get(addr, &token, "/api/map/overworld/tile/0/0/0", "");
    let etag = h
        .lines()
        .find_map(|l| l.strip_prefix("ETag: "))
        .unwrap()
        .to_string();
    let t = Tile::decode(&bytes).unwrap();
    assert_ne!(t.color[0], 0, "explored chunk shows");
    assert_eq!(
        t.color[40 * 64 + 40],
        0,
        "unexplored cell is blank for this account"
    );
    let (h, b) = get(
        addr,
        &token,
        "/api/map/overworld/tile/0/0/0",
        &format!("If-None-Match: {etag}\r\n"),
    );
    assert!(h.starts_with("HTTP/1.1 304") && b.is_empty());
    assert!(get(addr, &token, "/api/map/nether/tile/0/0/0", "")
        .0
        .starts_with("HTTP/1.1 404"));
    assert!(get(addr, &token, "/api/map/overworld/tile/9/0/0", "")
        .0
        .starts_with("HTTP/1.1 404"));
    assert!(get(addr, &token, "/api/map/overworld/tile/x/0/0", "")
        .0
        .starts_with("HTTP/1.1 400"));
    assert!(get(addr, &token, "/api/map/overworld/layer/waypoints", "")
        .1
        .starts_with(br#"{"kind":"waypoints""#));
    assert!(get(addr, &token, "/api/map/overworld/layer/secret", "")
        .0
        .starts_with("HTTP/1.1 404"));
    *world.0.lock().unwrap() = 90;
    map.invalidate_chunk("overworld", 0, 0);
    std::thread::sleep(std::time::Duration::from_millis(600));
    let (h2, _) = get(
        addr,
        &token,
        "/api/map/overworld/tile/0/0/0",
        &format!("If-None-Match: {etag}\r\n"),
    );
    assert!(
        h2.starts_with("HTTP/1.1 200"),
        "changed tile is served again"
    );
}
