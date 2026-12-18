use crate::ops::History;
use crate::{Digest, OpId, OpTable, PlayerId, SessionError, SessionError::BadBytes};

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
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![1];
        let players = self
            .players
            .iter()
            .filter(|(_, h)| h.retired != 0 || !h.done.is_empty());
        out.extend((players.clone().count() as u64).to_le_bytes());
        for (p, h) in players {
            for v in [p.0, h.retired, h.done.len() as u64] {
                out.extend(v.to_le_bytes());
            }
            for (op, (d, b)) in &h.done {
                for v in [op.0, d.0, b.len() as u64] {
                    out.extend(v.to_le_bytes());
                }
                out.extend(b);
            }
        }
        out
    }

    pub fn from_bytes(bytes: &[u8], window: usize) -> Result<Self, SessionError> {
        let mut input = Input(bytes);
        if input.take(1)? != [1] {
            return Err(BadBytes("unsupported version"));
        }
        let mut table = Self::new(window);
        for _ in 0..input.length()? {
            let p = PlayerId(input.number()?);
            if table
                .players
                .last_key_value()
                .is_some_and(|(last, _)| *last >= p)
            {
                return Err(BadBytes("player order"));
            }
            let mut h = History::default();
            h.retired = input.number()?;
            let count = input.length()?;
            if h.retired == 0 && count == 0 {
                return Err(BadBytes("empty history"));
            }
            let mut previous = h.retired;
            for _ in 0..count {
                let op = OpId(input.number()?);
                if op.0 <= previous {
                    return Err(BadBytes("operation order"));
                }
                previous = op.0;
                let digest = Digest(input.number()?);
                let len = input.length()?;
                let result = input.take(len)?;
                h.done.insert(op, (digest, result.to_vec()));
                h.trim(window);
            }
            table.players.insert(p, h);
        }
        if !input.0.is_empty() {
            return Err(BadBytes("trailing bytes"));
        }
        Ok(table)
    }
}
