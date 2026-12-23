//! 坐标进出 [`Enc`]/[`Dec`]：字节格式仍由 `mw_coord` 决定，默认即小端 `i32`。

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
    // 64 位是变长写法，逐字节喂给 `mw_coord` 直到读出一个完整坐标；最长 10 字节。
    loop {
        bytes.push(d.u8()?);
        match mw_runtime::take(&mut &bytes[..]) {
            Ok(v) => return Ok(v),
            Err(e) if bytes.len() >= 10 => return Err(e.to_string()),
            Err(_) => {}
        }
    }
}
