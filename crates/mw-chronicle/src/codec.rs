//! 小端记录按基地编号分组。只存有序的变更，重建时按顺序恢复同刻序号和分钟索引。
use crate::{Change, ChronError, Chronicle, History, Snapshot};
use mw_coord::Coord;
use ChronError::Corrupt;

const VERSION: u8 = 1;
fn fnv64(bytes: &[u8]) -> [u8; 8] {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
        .to_le_bytes()
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], ChronError> {
        let (x, tail) = self.0.split_at_checked(N).ok_or(Corrupt)?;
        self.0 = tail;
        x.try_into().map_err(|_| Corrupt)
    }
    fn wide(&mut self) -> Result<u64, ChronError> {
        Ok(u64::from_le_bytes(self.take()?))
    }
    fn count(&mut self) -> Result<usize, ChronError> {
        self.wide()?.try_into().map_err(|_| Corrupt)
    }
    fn history(&mut self, base: u32, cap: usize) -> Result<History, ChronError> {
        let last_ms = match self.take()? {
            [0] => None,
            [1] => Some(self.wide()?),
            _ => return Err(Corrupt),
        };
        let mut h = History {
            anchor_limit: self.wide()?,
            ..History::default()
        };
        let count = self.count()?;
        if count > cap || count > self.0.len() / 24 {
            return Err(Corrupt);
        }
        for _ in 0..count {
            let c = Change {
                base,
                at_ms: self.wide()?,
                x: Coord::from_le_bytes(self.take()?),
                y: Coord::from_le_bytes(self.take()?),
                z: Coord::from_le_bytes(self.take()?),
                block: u32::from_le_bytes(self.take()?),
            };
            h.insert(c).map_err(|_| Corrupt)?;
        }
        if h.changes.len() != count || (count != 0 && last_ms != h.last_ms) {
            return Err(Corrupt);
        }
        h.last_ms = last_ms;
        let snapshots = self.count()?;
        if snapshots > self.0.len() / 16 {
            return Err(Corrupt);
        }
        for i in 0..snapshots {
            let at_ms = self.wide()?;
            if i > 0
                && (at_ms <= h.anchor_limit
                    || h.snapshots
                        .last_key_value()
                        .is_some_and(|(&t, _)| t >= at_ms))
            {
                return Err(Corrupt);
            }
            h.snapshots.insert(
                at_ms,
                Snapshot {
                    base,
                    at_ms,
                    id: self.wide()?,
                },
            );
        }
        if last_ms.is_none() && snapshots == 0 {
            return Err(Corrupt);
        }
        Ok(h)
    }
}

impl Chronicle {
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![VERSION];
        bytes.extend((self.max_changes_per_base as u64).to_le_bytes());
        bytes.extend((self.bases.len() as u64).to_le_bytes());
        for (&base, h) in &self.bases {
            bytes.extend(base.to_le_bytes());
            bytes.push(h.last_ms.is_some().into());
            if let Some(at) = h.last_ms {
                bytes.extend(at.to_le_bytes());
            }
            bytes.extend(h.anchor_limit.to_le_bytes());
            bytes.extend((h.changes.len() as u64).to_le_bytes());
            for c in h.changes.values() {
                bytes.extend(c.at_ms.to_le_bytes());
                bytes.extend(c.x.to_le_bytes());
                bytes.extend(c.y.to_le_bytes());
                bytes.extend(c.z.to_le_bytes());
                bytes.extend(c.block.to_le_bytes());
            }
            bytes.extend((h.snapshots.len() as u64).to_le_bytes());
            for s in h.snapshots.values() {
                bytes.extend(s.at_ms.to_le_bytes());
                bytes.extend(s.id.to_le_bytes());
            }
        }
        bytes.extend(fnv64(&bytes));
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, ChronError> {
        let (payload, check) = bytes.split_at(bytes.len().saturating_sub(8));
        let (&version, body) = payload.split_first().ok_or(Corrupt)?;
        if version != VERSION {
            return Err(ChronError::Version);
        }
        if fnv64(payload) != check {
            return Err(Corrupt);
        }
        let mut r = Reader(body);
        let mut result = Self::new(r.count()?);
        let bases = r.count()?;
        for _ in 0..bases {
            let base = u32::from_le_bytes(r.take()?);
            if result
                .bases
                .last_key_value()
                .is_some_and(|(&b, _)| b >= base)
            {
                return Err(Corrupt);
            }
            result
                .bases
                .insert(base, r.history(base, result.max_changes_per_base)?);
        }
        if !r.0.is_empty() {
            return Err(Corrupt);
        }
        Ok(result)
    }
}
