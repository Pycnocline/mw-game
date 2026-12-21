//! 按队伍记录到过的区块：每队一张 [`FogMap`]，存成独立的 `fog.bin`。

use mw_maptile::FogMap;
use std::collections::BTreeMap;
use std::sync::Mutex;

const MAGIC: &[u8; 4] = b"WF01";
/// 存档里最多接受的队伍数，防止损坏文件撑爆内存。
const MAX_TEAMS: usize = 1 << 20;

/// 各队伍已探索区块；网关线程读、权威线程写。
#[derive(Default)]
pub struct FogStore {
    teams: Mutex<BTreeMap<u64, FogMap>>,
}

impl FogStore {
    /// 空存储：没有任何队伍探索过任何区块。
    pub fn new() -> Self {
        Self::default()
    }

    /// 标记队伍到过区块列 `(cx, cz)`，返回是否新到过。
    pub fn explore(&self, team: u64, cx: i32, cz: i32) -> bool {
        let Ok(mut teams) = self.teams.lock() else {
            return false;
        };
        teams.entry(team).or_default().explore(cx, cz)
    }

    /// 队伍的探索图副本；没有记录的队伍返回空图（什么都看不到）。
    pub fn team(&self, team: u64) -> FogMap {
        self.teams
            .lock()
            .ok()
            .and_then(|t| t.get(&team).cloned())
            .unwrap_or_default()
    }

    /// 稳定字节：魔数、队伍数，再按队伍编号升序写 `team(u64) + 长度(u32) + 位图`。
    pub fn encode(&self) -> Vec<u8> {
        let teams = self.teams.lock().map(|t| t.clone()).unwrap_or_default();
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&(teams.len() as u32).to_le_bytes());
        for (team, fog) in &teams {
            let bytes = fog.encode();
            out.extend_from_slice(&team.to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&bytes);
        }
        out
    }

    /// 解析 [`FogStore::encode`] 的输出；任何不合规的字节都拒绝。
    pub fn decode(b: &[u8]) -> Option<Self> {
        let head = b.get(..8)?;
        if &head[..4] != MAGIC {
            return None;
        }
        let count = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
        if count > MAX_TEAMS {
            return None;
        }
        let mut at = 8;
        let mut teams = BTreeMap::new();
        for _ in 0..count {
            let h = b.get(at..at + 12)?;
            let team = u64::from_le_bytes(h[..8].try_into().ok()?);
            let len = u32::from_le_bytes(h[8..].try_into().ok()?) as usize;
            at += 12;
            let fog = FogMap::decode(b.get(at..at.checked_add(len)?)?).ok()?;
            at += len;
            teams.insert(team, fog).is_none().then_some(())?;
        }
        (at == b.len()).then_some(Self {
            teams: Mutex::new(teams),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_strict_decode() {
        let s = FogStore::new();
        assert!(s.explore(7, 3, -2));
        assert!(!s.explore(7, 3, -2));
        s.explore(9, 100, 100);
        let bytes = s.encode();
        let back = FogStore::decode(&bytes).unwrap();
        assert!(back.team(7).is_explored(3, -2));
        assert!(!back.team(9).is_explored(3, -2));
        assert!(!back.team(1).is_explored(3, -2));
        assert_eq!(back.encode(), bytes);
        assert!(FogStore::decode(&bytes[..bytes.len() - 1]).is_none());
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(FogStore::decode(&extra).is_none());
        assert!(FogStore::decode(b"nope").is_none());
    }
}
