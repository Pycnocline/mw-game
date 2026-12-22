//! `MWG1` 回复里的搬运车段：`数量 u32 · 每辆 [出发 3×i32 · 到达 3×i32 · 平走高度 i32 ·
//! 千分进度 u16 · 每秒千分 u16 · 件数 u16 · 颜色 u32 · 路线点数 u8 · 每点 3×i32]`，小端。
//! 有路线的是地面机器人，没有的是顶棚下的搬运车。

use anyhow::{ensure, Context, Result};
use mw_factory_host::CartMark;

/// 回复里最多带的车数。
pub const MAX_CARTS: usize = 256;
/// 一条路线最多几个点，与厂房规则一致；更长的按搬运车发。
const MAX_STOPS: usize = 16;
const ENTRY: usize = 28 + 6 + 4 + 1;
const STOP: usize = 12;
pub(crate) const MAX_CART_BYTES: usize = 4 + MAX_CARTS * (ENTRY + MAX_STOPS * STOP);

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
        let fits = m.route.len() <= MAX_STOPS;
        let route = if fits { m.route.as_slice() } else { &[] };
        out.push(route.len() as u8);
        for v in route.iter().flatten() {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

/// 从头上切下 `n` 字节。
fn cut<'a>(bytes: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (head, rest) = bytes
        .split_at_checked(n)
        .context("truncated cart section")?;
    *bytes = rest;
    Ok(head)
}

/// 解出搬运车段，返回它和后面剩下的字节；拒绝超量、截断和越界的进度。
pub fn decode_carts(mut bytes: &[u8]) -> Result<(Vec<CartMark>, &[u8])> {
    let n = u32::from_le_bytes(cut(&mut bytes, 4)?.try_into()?) as usize;
    ensure!(n <= MAX_CARTS, "too many carts");
    let int = |raw: &[u8], i: usize| i32::from_le_bytes(std::array::from_fn(|b| raw[i * 4 + b]));
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let raw = cut(&mut bytes, ENTRY)?;
        let short = |i: usize| u32::from(u16::from_le_bytes([raw[28 + i * 2], raw[29 + i * 2]]));
        ensure!(short(0) <= 1000, "invalid cart progress");
        let stops = usize::from(raw[ENTRY - 1]);
        ensure!(stops <= MAX_STOPS, "cart route too long");
        let road = cut(&mut bytes, stops * STOP)?;
        let point = |p: &[u8]| std::array::from_fn(|i| int(p, i));
        out.push(CartMark {
            from: std::array::from_fn(|i| int(raw, i)),
            to: std::array::from_fn(|i| int(raw, i + 3)),
            cruise: int(raw, 6),
            permille: short(0),
            rate: short(1),
            count: short(2),
            color: u32::from_le_bytes(raw[34..38].try_into()?),
            route: road.chunks_exact(STOP).map(point).collect(),
        });
    }
    Ok((out, bytes))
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
            route: Vec::new(),
        }];
        let robot = CartMark {
            route: vec![[-2, 64, 9], [-2, 64, -30], [40, 64, -30]],
            ..carts[0].clone()
        };
        let carts = [carts, vec![robot]].concat();
        let mut bytes = encode_carts(&carts);
        bytes.extend_from_slice(&[7, 8]);
        let (got, rest) = decode_carts(&bytes).unwrap();
        assert_eq!((got, rest), (carts, &[7u8, 8][..]));
        for cut in [2, 20, bytes.len() - 3] {
            assert!(decode_carts(&bytes[..cut]).is_err());
        }
        assert!(decode_carts(&u32::MAX.to_le_bytes()).is_err());
    }
}
