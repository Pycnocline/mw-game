//! 录制文件：定长文件头加变长整数。记录的时间存成与前一条的差，文件小一半以上。

use crate::capture::{Capture, Kind, Record, SiteInfo, Thread};
use std::fmt;

const MAGIC: &[u8; 8] = b"MWTRACE\0";
const VERSION: u64 = 1;

/// 文件读不出来的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// 不是录制文件。
    NotACapture,
    /// 由别的格式版本写成。
    Version(u64),
    /// 内容残缺或互相矛盾。
    Corrupt,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotACapture => f.write_str("不是录制文件"),
            Self::Version(v) => write!(f, "录制文件的格式版本是 {v}，这里只认 {VERSION}"),
            Self::Corrupt => f.write_str("录制文件已损坏"),
        }
    }
}

impl std::error::Error for DecodeError {}

fn put(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    put(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

/// 有正有负的差值折成小的无符号数。
fn zigzag(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

fn unzigzag(v: u64) -> i64 {
    (v >> 1) as i64 ^ -((v & 1) as i64)
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn number(&mut self) -> Result<u64, DecodeError> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let (first, rest) = self.0.split_first().ok_or(DecodeError::Corrupt)?;
            self.0 = rest;
            let bits = u64::from(first & 0x7f);
            if shift == 63 && bits > 1 {
                break;
            }
            v |= bits << shift;
            if first & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(DecodeError::Corrupt)
    }

    fn small(&mut self) -> Result<u32, DecodeError> {
        self.number()?.try_into().map_err(|_| DecodeError::Corrupt)
    }

    /// 元素个数。每个元素至少占 `least` 字节，超过剩余长度的一定是坏的，不为它分配内存。
    fn count(&mut self, least: usize) -> Result<usize, DecodeError> {
        let n = self.small()? as usize;
        if n > self.0.len() / least {
            return Err(DecodeError::Corrupt);
        }
        Ok(n)
    }

    fn text(&mut self) -> Result<String, DecodeError> {
        let n = self.count(1)?;
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        String::from_utf8(head.to_vec()).map_err(|_| DecodeError::Corrupt)
    }

    fn record(&mut self, last: u64, sites: usize) -> Result<Record, DecodeError> {
        let tag = self.number()?;
        let site = u32::try_from(tag >> 2).map_err(|_| DecodeError::Corrupt)?;
        let kind = Kind::from_byte((tag & 3) as u8).ok_or(DecodeError::Corrupt)?;
        if site as usize >= sites {
            return Err(DecodeError::Corrupt);
        }
        let end = last.wrapping_add_signed(unzigzag(self.number()?));
        let start = end.checked_sub(self.number()?);
        Ok(Record {
            start: start.ok_or(DecodeError::Corrupt)?,
            end,
            site,
            kind,
            arg: self.number()?,
        })
    }
}

impl Capture {
    /// 写成文件内容。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        put(&mut out, VERSION);
        put(&mut out, self.meta.len() as u64);
        for (k, v) in &self.meta {
            put_text(&mut out, k);
            put_text(&mut out, v);
        }
        put(&mut out, self.sites.len() as u64);
        for s in &self.sites {
            put_text(&mut out, &s.name);
            put_text(&mut out, &s.file);
            put(&mut out, u64::from(s.line));
        }
        put(&mut out, self.threads.len() as u64);
        for t in &self.threads {
            put_text(&mut out, &t.name);
            put(&mut out, t.records.len() as u64);
            let mut last = 0u64;
            for r in &t.records {
                put(&mut out, (u64::from(r.site) << 2) | r.kind as u64);
                put(&mut out, zigzag(r.end.wrapping_sub(last) as i64));
                put(&mut out, r.end.saturating_sub(r.start));
                put(&mut out, r.arg);
                last = r.end;
            }
        }
        out
    }

    /// 读回文件内容。内容不可信也不会崩溃或过量占用内存。
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let body = bytes.strip_prefix(MAGIC).ok_or(DecodeError::NotACapture)?;
        let mut r = Reader(body);
        let version = r.number()?;
        if version != VERSION {
            return Err(DecodeError::Version(version));
        }
        let mut c = Self::default();
        for _ in 0..r.count(2)? {
            c.meta.push((r.text()?, r.text()?));
        }
        for _ in 0..r.count(3)? {
            c.sites.push(SiteInfo {
                name: r.text()?,
                file: r.text()?,
                line: r.small()?,
            });
        }
        for _ in 0..r.count(2)? {
            let name = r.text()?;
            let count = r.count(4)?;
            let mut records = Vec::with_capacity(count);
            let mut last = 0;
            for _ in 0..count {
                let record = r.record(last, c.sites.len())?;
                last = record.end;
                records.push(record);
            }
            c.threads.push(Thread { name, records });
        }
        if r.0.is_empty() {
            Ok(c)
        } else {
            Err(DecodeError::Corrupt)
        }
    }
}

#[cfg(test)]
mod tests;
