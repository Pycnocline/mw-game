//! 路标分享：把路标编成一段可复制的短码，对方可保存或临时作为光柱。

use mw_coord::coord;
use std::fmt::Write;

use crate::tools_map_waypoints_later::waypoints::{Waypoint, WaypointManager, WpColor};

/// 短码前缀，同时是格式版本。
pub const SHARE_PREFIX: &str = "W1-";

/// 短码解析失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareError {
    /// 前缀不对。
    BadPrefix,
    /// 不是十六进制或长度不对。
    BadText,
    /// 校验没通过（抄错了）。
    BadChecksum,
    /// 内容字段不全或数值非法。
    BadFields,
}

/// 对方收到后的处理。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiveAs {
    /// 保存为普通路标。
    Save,
    /// 只作为临时光柱。
    Temporary,
}

fn checksum(bytes: &[u8]) -> u16 {
    let mut h: u32 = 0x811c;
    for b in bytes {
        h = (h ^ u32::from(*b)).wrapping_mul(16_777_619) & 0xffff;
    }
    h as u16
}

/// 把路标编成短码：`W1-` 加十六进制内容与 4 位校验。内容为 `名称\x1fx,y,z\x1f维度\x1f颜色\x1f图标`。
pub fn encode(w: &Waypoint) -> String {
    let body = format!(
        "{}\x1f{},{},{}\x1f{}\x1f{}\x1f{}",
        w.name,
        w.pos.0,
        w.pos.1,
        w.pos.2,
        w.dim,
        w.color.index(),
        w.icon
    );
    let mut hex = String::with_capacity(body.len() * 2);
    for b in body.bytes() {
        let _ = write!(hex, "{b:02x}");
    }
    format!("{SHARE_PREFIX}{hex}{:04x}", checksum(body.as_bytes()))
}

/// 解析短码，返回路标（编号 0、启用、非死亡点、非临时，收下时再分配编号）。
pub fn decode(code: &str) -> Result<Waypoint, ShareError> {
    let rest = code
        .trim()
        .strip_prefix(SHARE_PREFIX)
        .ok_or(ShareError::BadPrefix)?;
    if rest.len() < 4 || rest.len() % 2 != 0 || !rest.is_ascii() {
        return Err(ShareError::BadText);
    }
    let (hex, sum) = rest.split_at(rest.len() - 4);
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16))
        .collect::<Result<_, _>>()
        .map_err(|_| ShareError::BadText)?;
    let want = u16::from_str_radix(sum, 16).map_err(|_| ShareError::BadText)?;
    if checksum(&bytes) != want {
        return Err(ShareError::BadChecksum);
    }
    let body = String::from_utf8(bytes).map_err(|_| ShareError::BadText)?;
    let f: Vec<&str> = body.split('\x1f').collect();
    let [name, pos, dim, color, icon] = f[..] else {
        return Err(ShareError::BadFields);
    };
    let p: Vec<i32> = pos.split(',').filter_map(|v| v.parse().ok()).collect();
    let [x, y, z] = p[..] else {
        return Err(ShareError::BadFields);
    };
    let color = color
        .parse::<u8>()
        .ok()
        .and_then(WpColor::from_index)
        .ok_or(ShareError::BadFields)?;
    let icon = icon.parse::<u16>().map_err(|_| ShareError::BadFields)?;
    Ok(Waypoint {
        id: 0,
        name: name.to_owned(),
        pos: (coord(x), coord(y), coord(z)),
        dim: dim.to_owned(),
        enabled: true,
        color,
        icon,
        death: false,
        temporary: false,
    })
}

impl WaypointManager {
    /// 收下别人分享的短码：保存为普通路标，或只作为临时光柱。返回新路标编号。
    pub fn receive(&mut self, code: &str, how: ReceiveAs) -> Result<u32, ShareError> {
        let w = decode(code)?;
        let id = self.push(&w.name, w.pos, &w.dim, false, how == ReceiveAs::Temporary);
        self.set_color(id, w.color);
        self.set_icon(id, w.icon);
        Ok(id)
    }
}
