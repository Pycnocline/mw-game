//! 线缆断面段，随在途货回复一起下发：`数量 u16 · 每格 [格 3×i32 · 掩码 u8]`，小端。

use anyhow::{ensure, Context, Result};

pub(super) const MAX_CUTS: usize = 1024;
/// 一格的坐标和掩码。
type Cut = ([i32; 3], u8);
const ENTRY: usize = 13;
pub(super) const MAX_CUT_BYTES: usize = 2 + MAX_CUTS * ENTRY;

pub(super) fn encode_cuts(cuts: &[Cut]) -> Vec<u8> {
    let cuts = &cuts[..cuts.len().min(MAX_CUTS)];
    let mut out = (cuts.len() as u16).to_le_bytes().to_vec();
    for (cell, mask) in cuts {
        cell.iter().for_each(|v| out.extend(v.to_le_bytes()));
        out.push(*mask);
    }
    out
}

/// 返回断面表和剩下的字节。
pub(super) fn decode_cuts(bytes: &[u8]) -> Result<(Vec<Cut>, &[u8])> {
    let (head, rest) = bytes.split_first_chunk::<2>().context("truncated cuts")?;
    let n = usize::from(u16::from_le_bytes(*head));
    ensure!(n <= MAX_CUTS, "too many cuts");
    let (body, rest) = rest.split_at_checked(n * ENTRY).context("truncated cuts")?;
    let cuts = body.chunks_exact(ENTRY).map(|e| {
        let at = |i: usize| i32::from_le_bytes([e[i], e[i + 1], e[i + 2], e[i + 3]]);
        ([at(0), at(4), at(8)], e[12])
    });
    Ok((cuts.collect(), rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_survive_the_wire_and_truncation_is_rejected() {
        let cuts = vec![([1, -2, 3], 0b101)];
        let mut bytes = encode_cuts(&cuts);
        bytes.push(9);
        assert_eq!(decode_cuts(&bytes).unwrap(), (cuts, &[9u8][..]));
        assert!(decode_cuts(&bytes[..10]).is_err());
    }
}
