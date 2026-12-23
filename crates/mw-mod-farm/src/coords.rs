//! 模块自己的字节编码器里写世界坐标：默认 32 位时仍是小端四字节，宽坐标下是变长整数。
use mw_genome::{Dec, Enc};
use mw_runtime::Coord;

pub(crate) fn put(e: &mut Enc, v: Coord) {
    let mut bytes = Vec::new();
    mw_runtime::put(&mut bytes, v);
    for b in bytes {
        e.u8(b);
    }
}

pub(crate) fn take(d: &mut Dec<'_>) -> Result<Coord, String> {
    let mut bytes = Vec::new();
    loop {
        bytes.push(d.u8()?);
        match mw_runtime::take(&mut &bytes[..]) {
            Ok(v) => return Ok(v),
            Err(e) if bytes.len() >= 10 => return Err(e.to_string()),
            Err(_) => {}
        }
    }
}
