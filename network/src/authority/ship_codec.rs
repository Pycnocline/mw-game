//! `MWG1` 回复里的货船段：`数量 u32 · 每艘 [两个船位各 3×i32 与朝向 u8 · 全程毫秒 u32 ·
//! 剩余毫秒 u32 · 在开 u8 · 箱数 u16]`，小端。

use anyhow::{ensure, Context, Result};
use mw_factory_host::{Berth, ShipMark};

/// 回复里最多带的船数。
pub const MAX_SHIPS: usize = 64;
const BERTH: usize = 13;
const ENTRY: usize = 2 * BERTH + 4 + 4 + 1 + 2;
pub(crate) const MAX_SHIP_BYTES: usize = 4 + MAX_SHIPS * ENTRY;

/// 编码为规范小端字节，超出上限的部分丢掉。
pub fn encode_ships(ships: &[ShipMark]) -> Vec<u8> {
    let ships = &ships[..ships.len().min(MAX_SHIPS)];
    let mut out = Vec::with_capacity(4 + ships.len() * ENTRY);
    out.extend((ships.len() as u32).to_le_bytes());
    for s in ships {
        for b in [s.from, s.to] {
            out.extend(b.at.iter().flat_map(|v| v.to_le_bytes()));
            out.push(b.turn);
        }
        out.extend(s.total_ms.to_le_bytes());
        out.extend(s.left_ms.min(s.total_ms).to_le_bytes());
        out.push(u8::from(s.sailing));
        out.extend(u16::try_from(s.boxes).unwrap_or(u16::MAX).to_le_bytes());
    }
    out
}

/// 解出货船段，返回它和后面剩下的字节；拒绝超量、截断和越界的值。
pub fn decode_ships(bytes: &[u8]) -> Result<(Vec<ShipMark>, &[u8])> {
    let (head, rest) = bytes.split_at_checked(4).context("truncated ships")?;
    let n = u32::from_le_bytes(head.try_into()?) as usize;
    ensure!(n <= MAX_SHIPS, "too many ships");
    let (body, rest) = rest
        .split_at_checked(n * ENTRY)
        .context("truncated ships")?;
    let word = |raw: &[u8], at: usize| <[u8; 4]>::try_from(&raw[at..at + 4]).unwrap_or_default();
    let berth = |raw: &[u8]| -> Result<Berth> {
        ensure!(raw[12] < 4, "invalid berth facing");
        Ok(Berth {
            at: std::array::from_fn(|i| i32::from_le_bytes(word(raw, i * 4))),
            turn: raw[12],
        })
    };
    let ships = body.chunks_exact(ENTRY).map(|raw| {
        let tail = &raw[2 * BERTH..];
        let (total_ms, left_ms) = (
            u32::from_le_bytes(word(tail, 0)),
            u32::from_le_bytes(word(tail, 4)),
        );
        ensure!(left_ms <= total_ms && tail[8] < 2, "invalid voyage");
        Ok(ShipMark {
            from: berth(&raw[..BERTH])?,
            to: berth(&raw[BERTH..2 * BERTH])?,
            total_ms,
            left_ms,
            sailing: tail[8] == 1,
            boxes: u32::from(u16::from_le_bytes([tail[9], tail[10]])),
        })
    });
    Ok((ships.collect::<Result<_>>()?, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_round_trip_and_bad_bytes_are_refused() {
        let berth = |x, turn| Berth {
            at: [x, 62, -9],
            turn,
        };
        let ship = ShipMark {
            from: berth(-700, 3),
            to: berth(900, 1),
            total_ms: 100_000,
            left_ms: 40_050,
            sailing: true,
            boxes: 64,
        };
        let moored = ShipMark {
            sailing: false,
            left_ms: 100_000,
            boxes: 0,
            ..ship
        };
        let mut bytes = encode_ships(&[ship, moored]);
        bytes.extend([7, 8]);
        let (got, rest) = decode_ships(&bytes).unwrap();
        assert_eq!((got, rest), (vec![ship, moored], &[7u8, 8][..]));
        for cut in [2, 20, bytes.len() - 3] {
            assert!(decode_ships(&bytes[..cut]).is_err());
        }
        let mut wrong = bytes.clone();
        wrong[4 + 12] = 4;
        assert!(decode_ships(&wrong).is_err());
        assert!(decode_ships(&u32::MAX.to_le_bytes()).is_err());
    }
}
