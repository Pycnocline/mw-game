use crate::ledger::{Payload, ReceiptLedger};
use crate::ops::History;
use crate::{Digest, OpId, OpTable, PlayerId, SessionError, SessionError::BadBytes};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Weak;

struct Input<'a>(&'a [u8]);
impl<'a> Input<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], SessionError> {
        let (front, rest) = self.0.split_at_checked(n).ok_or(BadBytes("truncated"))?;
        self.0 = rest;
        Ok(front)
    }
    fn number(&mut self) -> Result<u64, SessionError> {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(self.take(8)?);
        Ok(u64::from_le_bytes(bytes))
    }
    fn length(&mut self) -> Result<usize, SessionError> {
        usize::try_from(self.number()?).map_err(|_| BadBytes("length overflow"))
    }
}

impl OpTable {
    /// Format 1. LE u64 player count, then (player, retired, count,
    /// [operation, digest, length, payload]...) in strictly ascending key order.
    /// 被账本淘汰的回执不写出，下界取淘汰后的有效下界，所以恢复后去重记录不丢。
    pub fn to_bytes(&self) -> Vec<u8> {
        // Every missing payload proves retirement. Never rely on a failed Weak
        // upgrade to synchronize with a separate load of the retirement counter.
        let live = |h: &History| {
            let mut entries = Vec::with_capacity(h.done.len());
            let mut missing = 0;
            for (&op, (d, slot)) in &h.done {
                if let Some(data) = slot.upgrade() {
                    entries.push((op, *d, data));
                } else {
                    missing = missing.max(op.0);
                }
            }
            let floor = h.prefix().max(missing);
            entries.retain(|(op, _, _)| op.0 > floor);
            (floor, entries)
        };
        let rows: Vec<_> = self
            .players
            .iter()
            .map(|(p, h)| (*p, live(h)))
            .filter(|(_, (floor, entries))| *floor != 0 || !entries.is_empty())
            .collect();
        let mut out = vec![1];
        out.extend((rows.len() as u64).to_le_bytes());
        for (p, (floor, entries)) in rows {
            for v in [p.0, floor, entries.len() as u64] {
                out.extend(v.to_le_bytes());
            }
            for (op, d, b) in entries {
                for v in [op.0, d.0, (b.head().len() + b.body().len()) as u64] {
                    out.extend(v.to_le_bytes());
                }
                out.extend_from_slice(b.head());
                out.extend_from_slice(b.body());
            }
        }
        out
    }

    /// 按窗口恢复，回执不限字节。
    pub fn from_bytes(bytes: &[u8], window: usize) -> Result<Self, SessionError> {
        use crate::ledger::LedgerConfig;
        Self::from_bytes_in(
            bytes,
            window,
            ReceiptLedger::new(LedgerConfig::unbounded()),
            0,
        )
    }

    /// 恢复到共享账本里。加载时同样按字节上限淘汰，保证恢复后总量不超限。
    pub fn from_bytes_in(
        bytes: &[u8],
        window: usize,
        ledger: Arc<ReceiptLedger>,
        rank: u8,
    ) -> Result<Self, SessionError> {
        // Validate every byte before a damaged save can evict live receipts.
        scan(bytes, None)?;
        let mut table = Self::with_ledger(window, ledger, rank);
        scan(bytes, Some(&mut table))?;
        Ok(table)
    }
}

fn scan(bytes: &[u8], mut table: Option<&mut OpTable>) -> Result<(), SessionError> {
    let mut input = Input(bytes);
    if input.take(1)? != [1] {
        return Err(BadBytes("unsupported version"));
    }
    let mut last = None;
    // The keys borrow the input. Weak handles never pin evicted reply bytes.
    let mut shared: HashMap<&[u8], Weak<Payload>> = HashMap::new();
    for _ in 0..input.length()? {
        let p = PlayerId(input.number()?);
        if last.is_some_and(|n| n >= p) {
            return Err(BadBytes("player order"));
        }
        last = Some(p);
        let retired = input.number()?;
        let count = input.length()?;
        if retired == 0 && count == 0 {
            return Err(BadBytes("empty history"));
        }
        if let Some(t) = table.as_deref_mut() {
            t.players
                .entry(p)
                .or_default()
                .retired
                .store(retired, std::sync::atomic::Ordering::Relaxed);
        }
        let mut previous = retired;
        for _ in 0..count {
            let op = OpId(input.number()?);
            if op.0 <= previous {
                return Err(BadBytes("operation order"));
            }
            previous = op.0;
            let digest = Digest(input.number()?);
            let len = input.length()?;
            let bytes = input.take(len)?;
            if let Some(t) = table.as_deref_mut() {
                let handle = shared.entry(bytes).or_default();
                let payload = handle.upgrade().unwrap_or_else(|| {
                    let data = Arc::new(Payload::plain(bytes.to_vec()));
                    *handle = Arc::downgrade(&data);
                    data
                });
                t.cache(p, op, digest, payload);
            }
        }
    }
    if !input.0.is_empty() {
        return Err(BadBytes("trailing bytes"));
    }
    Ok(())
}
