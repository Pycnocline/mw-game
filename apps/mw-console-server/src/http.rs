use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;

pub(crate) const MAX_BODY: usize = 2048;

pub(crate) struct Request {
    pub method: String,
    pub path: String,
    pub bearer: Option<String>,
    pub ws_key: Option<String>,
    pub body: Vec<u8>,
}

fn bad() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "bad request")
}

/// Reads one request. Heads over 8 KiB, bodies over 2 KiB and duplicate
/// security-relevant headers are rejected.
pub(crate) fn read_request(socket: &TcpStream) -> io::Result<Request> {
    let mut r = BufReader::new(socket.take(8192 + MAX_BODY as u64));
    let mut start = String::new();
    r.read_line(&mut start)?;
    let mut parts = start.split_whitespace();
    let (method, path) = match (parts.next(), parts.next(), parts.next()) {
        (Some(m), Some(p), Some("HTTP/1.1")) => (m.to_string(), p.to_string()),
        _ => return Err(bad()),
    };
    let (mut bearer, mut ws_key, mut length) = (None, None, 0usize);
    let mut head = start.len();
    loop {
        let mut h = String::new();
        r.read_line(&mut h)?;
        head += h.len();
        if head > 8192 {
            return Err(bad());
        }
        if h == "\r\n" {
            break;
        }
        let (name, value) = h.split_once(':').ok_or_else(bad)?;
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "authorization" => {
                if bearer.is_some() {
                    return Err(bad());
                }
                bearer = Some(value.strip_prefix("Bearer ").ok_or_else(bad)?.to_string());
            }
            "sec-websocket-key" => ws_key = Some(value.to_string()),
            "content-length" => length = value.parse().map_err(|_| bad())?,
            "transfer-encoding" => return Err(bad()),
            _ => {}
        }
    }
    if length > MAX_BODY {
        return Err(bad());
    }
    let mut body = vec![0; length];
    r.read_exact(&mut body)?;
    Ok(Request {
        method,
        path,
        bearer,
        ws_key,
        body,
    })
}

pub(crate) fn reply(s: &mut TcpStream, status: &str, mime: &str, body: &str) -> io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\n\
         Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Content-Security-Policy: default-src 'self'; connect-src 'self'; frame-ancestors 'none'; \
         base-uri 'none'; form-action 'none'\r\n\r\n{body}",
        body.len()
    )
}
