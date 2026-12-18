//! 仅回环地址的只读控制台。身份由服主设置，网页只能发送规则库允许的单行查询。
use mw_mod_chronicle::ChronicleSnapshot;
use mw_runtime::World;
use serde_json::json;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::Duration;

struct Console<'a> {
    snapshot: &'a ChronicleSnapshot,
    now: u64,
    player: u64,
    authorization: String,
    port: u16,
}

pub(crate) fn serve(world: &World, port: u16) -> Result<(), String> {
    let player = std::env::var("MW_CONSOLE_PLAYER")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|id| *id != 0)
        .ok_or("MW_CONSOLE_PLAYER 须为非零玩家编号")?;
    let secret = std::env::var("MW_CONSOLE_TOKEN")
        .ok()
        .filter(|s| (32..=256).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or("MW_CONSOLE_TOKEN 须为 32 到 256 个可见的单字节字符")?;
    let (_, snapshot) = world
        .snapshot::<ChronicleSnapshot>()
        .ok_or("年表模块未启用")?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| e.to_string())?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let service = Console {
        snapshot,
        now: world.now_ms(),
        player,
        authorization: format!("Bearer {secret}"),
        port: addr.port(),
    };
    eprintln!("console=http://{addr}/");
    for connection in listener.incoming() {
        let mut socket = connection.map_err(|e| e.to_string())?;
        if service.respond(&mut socket).is_err() {
            let _ = reply(&mut socket, "400 Bad Request", "text/plain", "请求无效");
        }
    }
    Ok(())
}

fn reply(socket: &mut TcpStream, status: &str, mime: &str, body: &str) -> io::Result<()> {
    write!(socket,"HTTP/1.1 {status}\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\n\
        Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
        Content-Security-Policy: default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\n\r\n{body}",
        body.len())
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "请求格式错误")
}

impl Console<'_> {
    fn respond(&self, socket: &mut TcpStream) -> io::Result<()> {
        socket.set_read_timeout(Some(Duration::from_secs(3)))?;
        socket.set_write_timeout(Some(Duration::from_secs(3)))?;
        let mut request = BufReader::new(socket.take(8192));
        let mut start = String::new();
        request.read_line(&mut start)?;
        let (mut host, mut auth, mut length) = (None, None, None);
        loop {
            let mut h = String::new();
            request.read_line(&mut h)?;
            if h == "\r\n" {
                break;
            }
            let (name, value) = h.split_once(':').ok_or_else(invalid)?;
            let value = value.trim();
            match name.to_ascii_lowercase().as_str() {
                "host" if host.is_none() => host = Some(value.to_string()),
                "authorization" if auth.is_none() => auth = Some(value.to_string()),
                "content-length" if length.is_none() => {
                    length = Some(value.parse::<usize>().map_err(|_| invalid())?)
                }
                "host" | "authorization" | "content-length" | "transfer-encoding" => {
                    return Err(invalid())
                }
                _ => {}
            }
        }
        let host = host.ok_or_else(invalid)?;
        if host != format!("127.0.0.1:{}", self.port) && host != format!("localhost:{}", self.port)
        {
            return Err(invalid());
        }
        let route = start.trim_end();
        let asset = match route {
            "GET /app.js HTTP/1.1" => {
                Some(("text/javascript", include_str!("../../../../web/app.js")))
            }
            "GET / HTTP/1.1" | "GET /index.html HTTP/1.1" => {
                Some(("text/html", include_str!("../../../../web/index.html")))
            }
            "GET /console.js HTTP/1.1" => Some((
                "text/javascript",
                include_str!("../../../../web/console.js"),
            )),
            "GET /style.css HTTP/1.1" => {
                Some(("text/css", include_str!("../../../../web/style.css")))
            }
            "GET /console.css HTTP/1.1" => {
                Some(("text/css", include_str!("../../../../web/console.css")))
            }
            _ => None,
        };
        if let Some((mime, body)) = asset {
            return reply(socket, "200 OK", mime, body);
        }
        if auth.as_deref() != Some(self.authorization.as_str()) {
            return reply(
                socket,
                "401 Unauthorized",
                "text/plain",
                "请提供有效的控制台令牌",
            );
        }
        match route {
            "GET /api/chronicle HTTP/1.1" => {
                let bases=self.snapshot.visible(self.player).map(|b| {
                    let diag=&self.snapshot.bases[&b.id];
                    let recent=b.recent.iter().map(|(at,block)|json!({"at_ms":at.to_string(),"block":block})).collect::<Vec<_>>();
                    json!({"id":b.id,"name":b.name,"changes":diag.changes,
                        "pending":diag.pending.len(),"expired":diag.expired.to_string(),"recent":recent})
                }).collect::<Vec<_>>();
                let body = json!({"now_ms":self.now.to_string(),"bases":bases}).to_string();
                reply(socket, "200 OK", "application/json", &body)
            }
            "POST /api/query HTTP/1.1" => {
                let n = length
                    .filter(|n| (1..=200).contains(n))
                    .ok_or_else(invalid)?;
                let mut bytes = vec![0; n];
                request.read_exact(&mut bytes)?;
                let text = std::str::from_utf8(&bytes).map_err(|_| invalid())?;
                match self.snapshot.query(self.player, text) {
                    Ok(value) => reply(socket, "200 OK", "text/plain", &value),
                    Err(reason) => reply(socket, "403 Forbidden", "text/plain", &reason),
                }
            }
            _ => reply(socket, "404 Not Found", "text/plain", "未知路径"),
        }
    }
}
