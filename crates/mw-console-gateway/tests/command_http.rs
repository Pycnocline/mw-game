use mw_console::{Envelope, Role, Scope};
use mw_console_gateway::{
    serve_with, CommandSink, FileSource, Gateway, Refusal, ServeConfig, Services,
};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

struct Desk(Mutex<Vec<String>>);

impl CommandSink for Desk {
    fn role(&self, _: u64, _: Scope) -> Option<Role> {
        Some(Role::Operate)
    }
    fn apply(&self, e: &Envelope) -> Result<Value, Refusal> {
        self.0.lock().unwrap().push(e.to_json());
        Ok(json!({"queued": true}))
    }
}

fn send(addr: SocketAddr, path: &str, token: Option<&str>, body: &str) -> (String, String) {
    let auth = token.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
    let mut s = TcpStream::connect(addr).unwrap();
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: x\r\n{auth}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_string(), body.to_string())
}

#[test]
fn a_paired_browser_places_an_order_through_the_sink_exactly_once() {
    let views = std::env::temp_dir().join(format!("mw-cmd-views-{}.json", std::process::id()));
    std::fs::write(&views, r#"{"version":1}"#).unwrap();
    let gw = Arc::new(Gateway::open(None).unwrap());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let code = gw.issue_code(9, now).unwrap();
    let desk = Arc::new(Desk(Mutex::new(Vec::new())));
    let svc = Arc::new(Services {
        orders: None,
        view: Arc::new(FileSource::new(&views)),
        map: None,
        commands: Some(desk.clone()),
        cameras: None,
    });
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || serve_with(l, gw, svc, ServeConfig::default()));

    let cmd = r#"{"account":9,"device":1,"op":1,"scope":{"team":1,"base":1},"expect":1,"cmd":{"type":"PlaceOrder","recipe":"gear","qty":2,"deadline_ms":null}}"#;
    assert!(send(addr, "/api/command", None, cmd).0.contains("401"));
    let (_, paired) = send(addr, "/api/pair", None, &format!(r#"{{"code":"{code}"}}"#));
    let paired: Value = serde_json::from_str(&paired).unwrap();
    let token = paired["token"].as_str().unwrap();
    assert_eq!(paired["device"], 1);

    let (status, body) = send(addr, "/api/command", Some(token), cmd);
    assert!(status.contains("200"), "{status} {body}");
    assert!(body.contains(r#""queued":true"#));
    let again = send(addr, "/api/command", Some(token), cmd);
    assert_eq!(again.1, body);
    assert_eq!(desk.0.lock().unwrap().len(), 1);
    let _ = std::fs::remove_file(views);
}
