//! 载荷字节的读写小工具：小端整数和带长度的字符串，读不到够就报 `Truncated`。

use crate::PayloadError;

/// 往字节里依次写字段。
#[derive(Debug, Default)]
pub struct Writer(Vec<u8>);

impl Writer {
    /// 空的写入器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 写一个字节。
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }

    /// 写一个小端 u32。
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// 写一个小端 u64。
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// 写一个字符串：u32 长度加 UTF-8 字节。
    pub fn str(&mut self, v: &str) -> &mut Self {
        self.u32(v.len() as u32);
        self.0.extend_from_slice(v.as_bytes());
        self
    }

    /// 取走写好的字节。
    pub fn finish(self) -> Vec<u8> {
        self.0
    }
}

/// 从字节里依次读字段，字节不够时返回 [`PayloadError::Truncated`]。
#[derive(Debug)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// 从头读 `bytes`。
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], PayloadError> {
        let end = self.at.checked_add(n).ok_or(PayloadError::Truncated)?;
        let out = self
            .bytes
            .get(self.at..end)
            .ok_or(PayloadError::Truncated)?;
        self.at = end;
        Ok(out)
    }

    /// 读一个字节。
    pub fn u8(&mut self) -> Result<u8, PayloadError> {
        Ok(self.take(1)?[0])
    }

    /// 读一个小端 u32。
    pub fn u32(&mut self) -> Result<u32, PayloadError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// 读一个小端 u64。
    pub fn u64(&mut self) -> Result<u64, PayloadError> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_le_bytes(a))
    }

    /// 读一个字符串；不是合法 UTF-8 算 [`PayloadError::Invalid`]。
    pub fn str(&mut self) -> Result<String, PayloadError> {
        let n = self.u32()? as usize;
        let b = self.take(n)?;
        String::from_utf8(b.to_vec()).map_err(|_| PayloadError::Invalid("字符串不是 UTF-8".into()))
    }

    /// 还剩多少字节没读。
    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.at
    }
}
