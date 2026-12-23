//! 停靠点段：`数量 u8 · 每处 [种类 u8 · 格 3×i32 · 朝上 3×i8 · 通电 u8]`，小端。随在途货回复一起下发。

use anyhow::{ensure, Context, Result};
use mw_factory_host::DockSpot;

/// 最多下发的停靠点数。
pub(super) const MAX_DOCKS: usize = 64;
const ENTRY: usize = 1 + 12 + 3 + 1;
pub(super) const MAX_DOCK_BYTES: usize = 1 + MAX_DOCKS * ENTRY;

pub(super) fn encode_docks(docks: &[DockSpot]) -> Vec<u8> {
    let docks = &docks[..docks.len().min(MAX_DOCKS)];
    let mut out = vec![docks.len() as u8];
    for d in docks {
        out.push(d.kind);
        d.cell.iter().for_each(|v| out.extend(v.to_le_bytes()));
        out.extend(d.up.map(|v| v.clamp(-1, 1) as i8 as u8));
        out.push(u8::from(d.powered));
    }
    out
}

/// 返回停靠点和剩下的字节。
pub(super) fn decode_docks(bytes: &[u8]) -> Result<(Vec<DockSpot>, &[u8])> {
    let (&n, rest) = bytes.split_first().context("truncated dock list")?;
    let n = usize::from(n);
    ensure!(
        n <= MAX_DOCKS && rest.len() >= n * ENTRY,
        "invalid dock list"
    );
    let (mine, rest) = rest.split_at(n * ENTRY);
    let docks = mine
        .chunks_exact(ENTRY)
        .map(|e| DockSpot {
            kind: e[0],
            cell: std::array::from_fn(|i| {
                i32::from_le_bytes(e[1 + i * 4..5 + i * 4].try_into().unwrap_or([0; 4]))
            }),
            up: std::array::from_fn(|i| i32::from(e[13 + i] as i8)),
            powered: e[16] != 0,
        })
        .collect();
    Ok((docks, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docks_survive_the_wire_and_truncation_is_rejected() {
        let docks = vec![DockSpot {
            kind: 1,
            cell: [-5, 90, 1 << 20],
            up: [0, -1, 0],
            powered: true,
        }];
        let mut bytes = encode_docks(&docks);
        bytes.push(9);
        assert_eq!(decode_docks(&bytes).unwrap(), (docks, &[9u8][..]));
        assert!(decode_docks(&bytes[..10]).is_err());
    }
}
