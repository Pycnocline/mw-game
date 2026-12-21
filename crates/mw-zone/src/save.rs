//! 队列的字节编码。小端整数，无依赖。忙闲统计不保存。

use std::collections::BTreeSet;

use crate::queue::Item;
use crate::scheduler::{Place, Scheduler, CLASSES};
use crate::{Boundary, Capacity, ZoneId, TICK_MS};

const VERSION: u8 = 1;
/// 刻号与序号的上限。正常运行到不了，超过说明存档坏了，也免得之后运算溢出。
const MAX_COUNT: u64 = u64::MAX / TICK_MS / 2;

/// 存档字节无法读取。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreError {
    /// 长度不够。
    Truncated,
    /// 版本不认识。
    Version(u8),
    /// 内容自相矛盾。
    Corrupt,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], RestoreError> {
        let (head, tail) = self
            .0
            .split_first_chunk::<N>()
            .ok_or(RestoreError::Truncated)?;
        self.0 = tail;
        Ok(*head)
    }
    fn u8(&mut self) -> Result<u8, RestoreError> {
        Ok(self.bytes::<1>()?[0])
    }
    fn u32(&mut self) -> Result<u32, RestoreError> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }
    fn u64(&mut self) -> Result<u64, RestoreError> {
        Ok(u64::from_le_bytes(self.bytes()?))
    }
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

impl Scheduler {
    /// 编成字节。同样的调用序列得到同样的字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        put64(&mut out, self.tick);
        put64(&mut out, self.seq);
        put32(&mut out, self.zones.len() as u32);
        for (id, zone) in &self.zones {
            put32(&mut out, id.0);
            put32(&mut out, zone.cap.units);
            put32(&mut out, zone.cap.per_request);
            put32(&mut out, zone.cap.slots);
            put64(&mut out, zone.borrowed_at);
        }
        put32(&mut out, self.boundaries.len() as u32);
        for b in &self.boundaries {
            put32(&mut out, b.a.0);
            put32(&mut out, b.b.0);
            put32(&mut out, b.units);
            out.push(u8::from(b.open));
        }
        put32(&mut out, self.places.len() as u32);
        let mut keys: Vec<u64> = self.places.keys().copied().collect();
        keys.sort_unstable();
        for key in keys {
            let place = &self.places[&key];
            put64(&mut out, key);
            match *place {
                Place::Held { zone } => {
                    out.push(0);
                    put32(&mut out, zone.0);
                }
                Place::Queued { zone, class, seq } => {
                    let queue = &self.zones[&zone].queues[class];
                    let (item, held) = match queue.ready.get(seq) {
                        Some(item) => (item, item.slot),
                        None => (queue.blocked.get(seq).expect("placed in this queue"), false),
                    };
                    out.push(1);
                    put32(&mut out, zone.0);
                    out.push(class as u8);
                    put64(&mut out, seq);
                    put32(&mut out, item.left);
                    out.push(u8::from(item.slot) | (u8::from(held) << 1));
                    put64(&mut out, item.since);
                }
            }
        }
        out
    }

    /// 从 [`Self::save`] 的字节恢复，之后的推进结果与未中断时一致。
    pub fn restore(bytes: &[u8]) -> Result<Self, RestoreError> {
        let mut r = Reader(bytes);
        let version = r.u8()?;
        if version != VERSION {
            return Err(RestoreError::Version(version));
        }
        let mut s = Scheduler::new();
        s.tick = r.u64()?;
        s.seq = r.u64()?;
        if s.tick > MAX_COUNT || s.seq > MAX_COUNT {
            return Err(RestoreError::Corrupt);
        }
        for _ in 0..r.u32()? {
            let id = ZoneId(r.u32()?);
            s.set_zone(
                id,
                Capacity {
                    units: r.u32()?,
                    per_request: r.u32()?,
                    slots: r.u32()?,
                },
            );
            let borrowed_at = r.u64()?;
            if borrowed_at > s.tick {
                return Err(RestoreError::Corrupt);
            }
            s.zones.get_mut(&id).expect("just set").borrowed_at = borrowed_at;
        }
        let mut boundaries = Vec::new();
        for _ in 0..r.u32()? {
            boundaries.push(Boundary {
                a: ZoneId(r.u32()?),
                b: ZoneId(r.u32()?),
                units: r.u32()?,
                open: r.u8()? != 0,
            });
        }
        s.set_boundaries(boundaries);
        // 序号在全部队列里唯一。
        let mut seqs = BTreeSet::new();
        for _ in 0..r.u32()? {
            let key = r.u64()?;
            let tag = r.u8()?;
            let zone = ZoneId(r.u32()?);
            let Some(target) = s.zones.get_mut(&zone) else {
                return Err(RestoreError::Corrupt);
            };
            if s.places.contains_key(&key) {
                return Err(RestoreError::Corrupt);
            }
            if tag == 0 {
                target.slots_used += 1;
                s.places.insert(key, Place::Held { zone });
                continue;
            }
            let class = usize::from(r.u8()?);
            let seq = r.u64()?;
            let left = r.u32()?;
            let flags = r.u8()?;
            let since = r.u64()?;
            // 标志：0 不占位，1 等位，3 已占位。
            if class >= CLASSES
                || left == 0
                || since > s.tick
                || seq >= s.seq
                || !matches!(flags, 0 | 1 | 3)
                || !seqs.insert(seq)
            {
                return Err(RestoreError::Corrupt);
            }
            let item = Item {
                seq,
                key,
                left,
                slot: flags & 1 != 0,
                since,
                given: (0, 0),
            };
            let queue = &mut target.queues[class];
            let set = if item.slot && flags & 2 == 0 {
                &mut queue.blocked
            } else {
                &mut queue.ready
            };
            if !set.insert(item) {
                return Err(RestoreError::Corrupt);
            }
            if flags & 2 != 0 {
                target.slots_used += 1;
            }
            target.queued += 1;
            s.busy.insert(zone);
            s.places.insert(key, Place::Queued { zone, class, seq });
        }
        if !r.0.is_empty() {
            return Err(RestoreError::Corrupt);
        }
        Ok(s)
    }
}
