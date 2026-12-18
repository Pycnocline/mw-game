use crate::{WireError, WireError::*, MAX_FRAME};
use mw_world::ChunkPos;

pub(crate) fn put(out: &mut Vec<u8>, mut n: u64) {
    while n >= 128 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}
pub(crate) fn coords(out: &mut Vec<u8>, pos: [i32; 3]) {
    for x in pos {
        put(out, ((x << 1) ^ (x >> 31)) as u32 as u64)
    }
}
pub(crate) fn header(pos: ChunkPos, rev: u64) -> Vec<u8> {
    let mut out = Vec::new();
    coords(&mut out, [pos.x, pos.y, pos.z]);
    put(&mut out, rev);
    out
}
pub(crate) fn bytes(out: &mut Vec<u8>, v: &[u8]) {
    put(out, v.len() as u64);
    out.extend_from_slice(v)
}

pub(crate) struct Input<'a>(pub &'a [u8]);
impl<'a> Input<'a> {
    pub fn new(b: &'a [u8]) -> Result<Self, WireError> {
        if b.len() > MAX_FRAME {
            return Err(TooLarge(b.len()));
        }
        Ok(Self(b))
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], WireError> {
        let (x, rest) = self.0.split_at_checked(n).ok_or(Truncated)?;
        self.0 = rest;
        Ok(x)
    }
    pub fn byte(&mut self) -> Result<u8, WireError> {
        Ok(self.take(1)?[0])
    }
    pub fn num(&mut self) -> Result<u64, WireError> {
        let mut n = 0;
        for shift in (0..=63).step_by(7) {
            let x = self.byte()?;
            if (shift == 63 && x > 1) || (shift > 0 && x == 0) {
                return Err(BadVarint);
            }
            n |= u64::from(x & 127) << shift;
            if x < 128 {
                return Ok(n);
            }
        }
        Err(BadVarint)
    }
    pub fn small(&mut self) -> Result<u32, WireError> {
        self.num()?.try_into().map_err(|_| BadVarint)
    }
    pub fn coords(&mut self) -> Result<[i32; 3], WireError> {
        let mut a = [0; 3];
        for x in &mut a {
            let n = self.small()?;
            *x = (n >> 1) as i32 ^ -((n & 1) as i32);
        }
        Ok(a)
    }
    pub fn header(&mut self) -> Result<(ChunkPos, u64), WireError> {
        let [x, y, z] = self.coords()?;
        Ok((ChunkPos::new(x, y, z), self.num()?))
    }
    pub fn next_rev(&mut self, base: u64) -> Result<u64, WireError> {
        let n = self.num()?;
        if n <= base {
            return Err(BadRun);
        }
        Ok(n)
    }
    pub fn block(&mut self, table_len: u32) -> Result<u32, WireError> {
        let b = self.small()?;
        if b >= table_len {
            return Err(BadPalette);
        }
        Ok(b)
    }
    pub fn bytes(&mut self) -> Result<&'a [u8], WireError> {
        let n = self.small()? as usize;
        self.take(n)
    }
    pub fn end(self) -> Result<(), WireError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(BadRun)
        }
    }
}
