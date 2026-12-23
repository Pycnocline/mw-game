//! 近期击杀记录：仅由 `Wildlife::kill` 写入，卸载/停放/普通移除不写入。
//! 经 `MWE1` + `b"D"` 按玩家授权区块过滤下发，与 `b"V"`、`b"H"` 同模式且兼容旧客户端。

use anyhow::{ensure, Result};
use mw_world::ChunkPos;
use std::collections::VecDeque;

/// 服务端保留的近期击杀记录上限。
const MAX_RECENT_DEATHS: usize = 128;
/// 单条编码字节数：`seq(u64) + actor_id(u64)`。
const ENTRY_BYTES: usize = 16;

/// 服务端近期击杀环形队列。
#[derive(Default)]
pub(super) struct RecentDeaths {
    next_seq: u64,
    entries: VecDeque<(u64, u64, ChunkPos)>,
}

impl RecentDeaths {
    /// 记录一次击杀并返回递增序号（从 1 开始）。
    pub(super) fn record(&mut self, actor_id: u64, chunk: ChunkPos) -> u64 {
        self.next_seq = self.next_seq.wrapping_add(1);
        if self.next_seq == 0 {
            self.next_seq = 1;
        }
        let seq = self.next_seq;
        if self.entries.len() == MAX_RECENT_DEATHS {
            self.entries.pop_front();
        }
        self.entries.push_back((seq, actor_id, chunk));
        seq
    }

    /// 编码 `visible` 返回 `true` 的击杀记录：`[u32 count][count * (u64 seq, u64 id)]` 小端。
    pub(super) fn encode_visible(&self, visible: impl Fn(ChunkPos) -> bool) -> Vec<u8> {
        let items: Vec<(u64, u64)> = self
            .entries
            .iter()
            .filter(|&&(_, _, chunk)| visible(chunk))
            .map(|&(seq, id, _)| (seq, id))
            .collect();
        let mut out = Vec::with_capacity(4 + items.len() * ENTRY_BYTES);
        out.extend_from_slice(&(items.len() as u32).to_le_bytes());
        for (seq, id) in items {
            out.extend_from_slice(&seq.to_le_bytes());
            out.extend_from_slice(&id.to_le_bytes());
        }
        out
    }
}

/// 解码 `MWE1/D` 回复中的 `(seq, actor_id)` 列表。
pub(super) fn decode_deaths(raw: &[u8]) -> Result<Vec<(u64, u64)>> {
    ensure!(raw.len() >= 4, "truncated actor death header");
    let count = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as usize;
    ensure!(count <= MAX_RECENT_DEATHS, "too many actor deaths");
    ensure!(
        raw.len() == 4 + count * ENTRY_BYTES,
        "invalid actor death frame length"
    );
    let mut out = Vec::with_capacity(count);
    for chunk in raw[4..].as_chunks::<ENTRY_BYTES>().0 {
        let seq = u64::from_le_bytes(chunk[0..8].try_into().expect("8 bytes"));
        let id = u64::from_le_bytes(chunk[8..16].try_into().expect("8 bytes"));
        out.push((seq, id));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_visibility_filter() {
        let mut deaths = RecentDeaths::default();
        let a = ChunkPos::new(0, 0, 0);
        let b = ChunkPos::new(5, 0, 5);
        assert_eq!(deaths.record(10, a), 1);
        assert_eq!(deaths.record(20, b), 2);
        assert_eq!(deaths.record(30, a), 3);

        let bytes = deaths.encode_visible(|p| p == a);
        assert_eq!(decode_deaths(&bytes).unwrap(), vec![(1, 10), (3, 30)]);
        assert!(decode_deaths(&bytes[..3]).is_err());
        assert!(decode_deaths(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn ring_caps_at_max_recent_deaths() {
        let mut deaths = RecentDeaths::default();
        let c = ChunkPos::new(0, 0, 0);
        for id in 0..(MAX_RECENT_DEATHS as u64 + 10) {
            deaths.record(id, c);
        }
        let decoded = decode_deaths(&deaths.encode_visible(|_| true)).unwrap();
        assert_eq!(decoded.len(), MAX_RECENT_DEATHS);
        assert_eq!(decoded.first().unwrap().1, 10);
        assert_eq!(decoded.last().unwrap().1, MAX_RECENT_DEATHS as u64 + 9);
    }
}
