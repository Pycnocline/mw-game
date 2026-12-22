//! 够 UPnP 用的最小 HTTP：只连 IP 地址，发 HTTP/1.0 请求免得回复分块，体积和时间都有上限。

use std::io::{self, Read, Write};
use std::net::{SocketAddr, SocketAddrV4, TcpStream};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(3);
const LIMIT: u64 = 256 * 1024;

/// 把 `http://a.b.c.d:端口/路径` 拆开；主机不是 IP 字面量时不认。
pub(super) fn split_url(url: &str) -> Option<(SocketAddrV4, String)> {
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let addr = host
        .parse()
        .ok()
        .or_else(|| Some(SocketAddrV4::new(host.parse().ok()?, 80)))?;
    Some((addr, format!("/{path}")))
}

fn exchange(addr: SocketAddrV4, request: &str) -> io::Result<(u16, String)> {
    let mut stream = TcpStream::connect_timeout(&SocketAddr::V4(addr), TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.write_all(request.as_bytes())?;
    let mut raw = Vec::new();
    // 有的路由器发完不断开，读超时时用已经收到的部分。
    if let Err(error) = stream.take(LIMIT).read_to_end(&mut raw) {
        if raw.is_empty() {
            return Err(error);
        }
    }
    let text = String::from_utf8_lossy(&raw);
    let status = text
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or(io::ErrorKind::InvalidData)?;
    let body = text.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    Ok((status, body.to_owned()))
}

pub(super) fn get(addr: SocketAddrV4, path: &str) -> io::Result<(u16, String)> {
    exchange(
        addr,
        &format!("GET {path} HTTP/1.0\r\nHost: {addr}\r\n\r\n"),
    )
}

pub(super) fn post(
    addr: SocketAddrV4,
    path: &str,
    header: &str,
    body: &str,
) -> io::Result<(u16, String)> {
    let request = format!(
        "POST {path} HTTP/1.0\r\nHost: {addr}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\n{header}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    exchange(addr, &request)
}
