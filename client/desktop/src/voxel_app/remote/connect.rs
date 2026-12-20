//! 远程连接表单解析：地址、证书信任策略、票据与传输模式（错误提示绝不包含票据原文）。

use mw_net::{Mode, PackRequirements, RemoteConfig, Trust, ENGINE_VERSION};
use mw_ui::{i18n::tr, ConnectMode};
use std::net::SocketAddr;

fn decode_hex32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn parse_trust(raw: &str) -> Result<Trust, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err(tr("desk.net.bad_trust"));
    }
    if s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(Trust::Pinned(s.to_ascii_lowercase()))
    } else {
        Ok(Trust::Public(s.to_owned()))
    }
}

fn parse_ticket(raw: &str) -> Result<[u8; 32], String> {
    let s = raw.trim();
    if let Some(bytes) = decode_hex32(s) {
        return Ok(bytes);
    }
    let bytes = std::fs::read(s).map_err(|_| tr("desk.net.ticket_file_err"))?;
    if bytes.len() == 32 {
        let mut out = [0u8; 32];
        out.copy_from_slice(&bytes);
        return Ok(out);
    }
    if let Ok(text) = std::str::from_utf8(&bytes) {
        if let Some(decoded) = decode_hex32(text.trim()) {
            return Ok(decoded);
        }
    }
    Err(tr("desk.net.bad_ticket"))
}

/// 将连接页文本表单解析为 [`RemoteConfig`]；错误提示绝不包含票据原文。
pub(in crate::voxel_app) fn parse_connect(
    addr: &str,
    trust: &str,
    ticket: &str,
    mode: ConnectMode,
) -> Result<RemoteConfig, String> {
    let addr: SocketAddr = addr.trim().parse().map_err(|_| tr("desk.net.bad_addr"))?;
    let trust = parse_trust(trust)?;
    let ticket = parse_ticket(ticket)?;
    let mode = match mode {
        ConnectMode::Auto => Mode::Auto,
        ConnectMode::Quic => Mode::Quic,
        ConnectMode::Tcp => Mode::Tcp,
    };
    Ok(RemoteConfig {
        addr,
        trust,
        ticket,
        mode,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
        appearance_pack: None,
    })
}
