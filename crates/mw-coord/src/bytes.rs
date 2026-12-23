//! 坐标的字节格式。翻转前后各有一种，由坐标宽度决定，写和读两边都只经这里：
//!
//! - 32 位：小端 `i32`，与翻转前的存档和协议逐字节相同。
//! - 64 位：[`put`] 用之字形映射后按 7 位一组变长写出，近处的坐标只占一到三字节；
//!   要按下标直接跳读的表用定长的 [`put_fixed`]，每个 [`LEN`] 字节。

use crate::{Coord, WIDE};

/// 定长写法里一个坐标的字节数。
pub const LEN: usize = std::mem::size_of::<Coord>();

/// 读坐标失败：字节不够、编码过长，或数值超出当前坐标宽度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadCoord;

impl std::fmt::Display for BadCoord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("坐标数据不完整或超出范围")
    }
}

impl std::error::Error for BadCoord {}

/// 以固定的 [`LEN`] 字节写一组坐标，给要按下标跳读的表用。
pub fn put_fixed(out: &mut Vec<u8>, p: [Coord; 3]) {
    p.into_iter()
        .for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
}

/// 读 `bytes` 从 `at` 起的一组定长坐标；越界返回 `None`。
pub fn fixed_at(bytes: &[u8], at: usize) -> Option<[Coord; 3]> {
    let part = bytes.get(at..at.checked_add(3 * LEN)?)?;
    let mut out = [0; 3];
    for (v, b) in out.iter_mut().zip(part.chunks_exact(LEN)) {
        *v = Coord::from_le_bytes(b.try_into().ok()?);
    }
    Some(out)
}

/// 写一个坐标。
pub fn put(out: &mut Vec<u8>, v: Coord) {
    if !WIDE {
        out.extend_from_slice(&v.to_le_bytes());
        return;
    }
    let wide = v as i64;
    let mut rest = ((wide << 1) ^ (wide >> 63)) as u64;
    while rest >= 0x80 {
        out.push(rest as u8 | 0x80);
        rest >>= 7;
    }
    out.push(rest as u8);
}

/// 写一组坐标。
pub fn put3(out: &mut Vec<u8>, p: [Coord; 3]) {
    p.into_iter().for_each(|v| put(out, v));
}

/// 从 `input` 开头读一个坐标，并把 `input` 移到其后。失败时 `input` 不动。
pub fn take(input: &mut &[u8]) -> Result<Coord, BadCoord> {
    if !WIDE {
        let (head, rest) = input.split_at_checked(LEN).ok_or(BadCoord)?;
        *input = rest;
        return Ok(Coord::from_le_bytes(head.try_into().map_err(|_| BadCoord)?));
    }
    let mut raw = 0u64;
    for (i, &b) in input.iter().take(10).enumerate() {
        let part = u64::from(b & 0x7f);
        // 第十组只剩一位有效；多余的零组也不收，同一坐标只有一种写法。
        if (i == 9 && part > 1) || (i > 0 && b == 0) {
            return Err(BadCoord);
        }
        raw |= part << (7 * i);
        if b < 0x80 {
            let v = (raw >> 1) as i64 ^ -((raw & 1) as i64);
            let v = crate::from_i64(v).ok_or(BadCoord)?;
            *input = &input[i + 1..];
            return Ok(v);
        }
    }
    Err(BadCoord)
}

/// 读一组坐标。失败时 `input` 不动。
pub fn take3(input: &mut &[u8]) -> Result<[Coord; 3], BadCoord> {
    let mut at = *input;
    let p = [take(&mut at)?, take(&mut at)?, take(&mut at)?];
    *input = at;
    Ok(p)
}
