//! `/api/map/...` routes. Every route is read-only and needs a valid token.
use crate::gateway::Gateway;
use crate::http::{reply, reply_bytes, reply_not_modified, Request};
use crate::map::MapService;
use mw_maptile::{TileKey, MAX_LEVEL, TILE};
use serde_json::json;
use std::io;
use std::net::TcpStream;

fn name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-:".contains(&b))
}

/// Handles a map path. Returns `Ok(false)` if the path is not a map path.
pub(crate) fn route(
    socket: &mut TcpStream,
    req: &Request,
    account: u64,
    map: &MapService,
) -> io::Result<bool> {
    let Some(rest) = req.path.strip_prefix("/api/map/") else {
        return Ok(false);
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let p = map.provider();
    match parts.as_slice() {
        ["dims"] => reply(
            socket,
            "200 OK",
            "application/json",
            &json!({"dims": p.dimensions()}).to_string(),
        )?,
        [dim, "meta"] if name_ok(dim) && p.dimensions().iter().any(|d| d == dim) => reply(
            socket,
            "200 OK",
            "application/json",
            &json!({"dim": dim, "tile": TILE, "levels": MAX_LEVEL + 1, "chunk": 16}).to_string(),
        )?,
        [dim, "tile", l, x, z] if name_ok(dim) => {
            let parsed = (l.parse::<u8>(), x.parse::<i32>(), z.parse::<i32>());
            let (Ok(level), Ok(tx), Ok(tz)) = parsed else {
                return reply(socket, "400 Bad Request", "text/plain", "瓦片坐标无效")
                    .map(|_| true);
            };
            match map.tile(account, dim, TileKey { level, tx, tz }) {
                Some(t) if req.if_none_match.as_deref() == Some(t.etag.as_str()) => {
                    reply_not_modified(socket, &t.etag)?
                }
                Some(t) => reply_bytes(socket, &t.etag, &t.bytes)?,
                None => reply(socket, "404 Not Found", "text/plain", "没有这个瓦片")?,
            }
        }
        [dim, "layer", kind] if name_ok(dim) && name_ok(kind) => {
            match p.layer(account, dim, kind) {
                Some(v) => reply(
                    socket,
                    "200 OK",
                    "application/json",
                    &json!({"kind": kind, "markers": v}).to_string(),
                )?,
                None => reply(socket, "404 Not Found", "text/plain", "没有这个图层")?,
            }
        }
        _ => reply(socket, "404 Not Found", "text/plain", "未知路径")?,
    }
    Ok(true)
}

/// Auth for map routes shares the gateway's token check.
pub(crate) fn authed(
    g: &Gateway,
    req: &Request,
    now_ms: u64,
) -> Result<u64, crate::gateway::GatewayError> {
    g.authenticate(req.bearer.as_deref().unwrap_or(""), now_ms)
        .map(|(a, _)| a)
}
