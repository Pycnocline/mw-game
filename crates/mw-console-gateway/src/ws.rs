//! Just enough WebSocket for server-to-browser pushes: handshake, text frames,
//! and reading one masked text frame from the client.
use std::io::{self, Read, Write};

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 20];
    for (i, x) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = ((c[0] as u32) << 16)
            | ((*c.get(1).unwrap_or(&0) as u32) << 8)
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

pub(crate) fn accept_key(key: &str) -> String {
    base64(&sha1(
        format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
    ))
}

pub(crate) fn handshake(w: &mut impl Write, key: &str) -> io::Result<()> {
    write!(
        w,
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: {}\r\n\r\n",
        accept_key(key)
    )
}

pub(crate) fn send_text(w: &mut impl Write, text: &str) -> io::Result<()> {
    send(w, 0x81, text.as_bytes())
}

pub(crate) fn send_binary(w: &mut impl Write, data: &[u8]) -> io::Result<()> {
    send(w, 0x82, data)
}

fn send(w: &mut impl Write, opcode: u8, b: &[u8]) -> io::Result<()> {
    let mut f = vec![opcode];
    match b.len() {
        n if n < 126 => f.push(n as u8),
        n if n < 65536 => {
            f.push(126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            f.push(127);
            f.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    f.extend_from_slice(b);
    w.write_all(&f)
}

/// What the client sent. Anything other than a short text frame ends the session.
pub(crate) enum Incoming {
    Text(String),
    Closed,
}

pub(crate) fn read_frame(r: &mut impl Read, max: usize) -> io::Result<Incoming> {
    let mut h = [0u8; 2];
    r.read_exact(&mut h)?;
    let (op, masked, len) = (h[0] & 15, h[1] & 128 != 0, (h[1] & 127) as usize);
    if h[0] & 128 == 0 || op != 1 || !masked || len > 125.min(max) {
        return Ok(Incoming::Closed);
    }
    let mut mask = [0u8; 4];
    r.read_exact(&mut mask)?;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    for (i, b) in buf.iter_mut().enumerate() {
        *b ^= mask[i % 4];
    }
    Ok(String::from_utf8(buf).map_or(Incoming::Closed, Incoming::Text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6455_example() {
        assert_eq!(
            accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn frames_round_trip() {
        let mut out = Vec::new();
        send_text(&mut out, "hi").unwrap();
        assert_eq!(out, [0x81, 2, b'h', b'i']);
        let masked = [0x81, 0x82, 1, 2, 3, 4, b'o' ^ 1, b'k' ^ 2];
        match read_frame(&mut &masked[..], 125).unwrap() {
            Incoming::Text(t) => assert_eq!(t, "ok"),
            Incoming::Closed => panic!(),
        }
        let unmasked = [0x81, 0x02, b'o', b'k'];
        assert!(matches!(
            read_frame(&mut &unmasked[..], 125).unwrap(),
            Incoming::Closed
        ));
    }
}
