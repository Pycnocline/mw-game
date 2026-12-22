//! `MWG1` 回复里的搬运车段：`数量 u32 · 每辆 [出发 3×i32 · 到达 3×i32 · 平走高度 i32 ·
//! 千分进度 u16 · 每秒千分 u16 · 件数 u16 · 颜色 u32]`，小端。

use anyhow::{ensure, Result};
use mw_factory_host::CartMark;

/// 回复里最多带的车数。
pub const MAX_CARTS: usize = 256;
const ENTRY: usize = 28 + 6 + 4;
pub(crate) const MAX_CART_BYTES: usize = 4 + MAX_CARTS * ENTRY;

/// 编码为规范小端字节，超出上限的部分丢掉。
pub fn encode_carts(carts: &[CartMark]) -> Vec<u8> {
    let carts = &carts[..carts.len().min(MAX_CARTS)];
    let mut out = Vec::with_capacity(4 + carts.len() * ENTRY);
    out.extend_from_slice(&(carts.len() as u32).to_le_bytes());
    for m in carts {
        for v in m.from.into_iter().chain(m.to).chain([m.cruise]) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in [m.permille.min(1000), m.rate, m.count] {
            out.extend_from_slice(&u16::try_from(v).unwrap_or(u16::MAX).to_le_bytes());
        }
        out.extend_from_slice(&m.color.to_le_bytes());
    }
    out
}

/// 解出搬运车段，返回它和后面剩下的字节；拒绝超量、截断和越界的进度。
pub fn decode_carts(bytes: &[u8]) -> Result<(Vec<CartMark>, &[u8])> {
    ensure!(bytes.len() >= 4, "truncated cart section");
    let n = u32::from_le_bytes(bytes[..4].try_into()?) as usize;
    ensure!(n <= MAX_CARTS, "too many carts");
    let end = 4 + n * ENTRY;
    ensure!(bytes.len() >= end, "truncated cart section");
    let mut out = Vec::with_capacity(n);
    for raw in bytes[4..end].chunks_exact(ENTRY) {
        let int = |i: usize| i32::from_le_bytes(std::array::from_fn(|b| raw[i * 4 + b]));
        let short = |i: usize| u32::from(u16::from_le_bytes([raw[28 + i * 2], raw[29 + i * 2]]));
        ensure!(short(0) <= 1000, "invalid cart progress");
        out.push(CartMark {
            from: std::array::from_fn(int),
            to: std::array::from_fn(|i| int(i + 3)),
            cruise: int(6),
            permille: short(0),
            rate: short(1),
            count: short(2),
            color: u32::from_le_bytes(raw[34..].try_into()?),
        });
    }
    Ok((out, &bytes[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carts_round_trip_and_leave_the_rest() {
        let carts = vec![CartMark {
            from: [-3, 64, 9],
            to: [40, 66, -9],
            cruise: 70,
            permille: 437,
            rate: 16,
            count: 64,
            color: 0x6b_b8e8,
        }];
        let mut bytes = encode_carts(&carts);
        bytes.extend_from_slice(&[7, 8]);
        let (got, rest) = decode_carts(&bytes).unwrap();
        assert_eq!((got, rest), (carts, &[7u8, 8][..]));
        assert!(decode_carts(&bytes[..20]).is_err());
        assert!(decode_carts(&u32::MAX.to_le_bytes()).is_err());
    }
}
