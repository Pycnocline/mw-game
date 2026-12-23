pub(crate) fn put(buf: &mut Vec<u8>, n: u32) {
    buf.extend(n.to_le_bytes());
}

pub(crate) fn text(buf: &mut Vec<u8>, s: &str) {
    put(buf, s.len() as u32);
    buf.extend(s.as_bytes());
}
pub(crate) struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Result<Self, String> {
        let mut d = Self(data);
        if d.byte()? != 1 {
            return Err("unknown diet version".into());
        }
        Ok(d)
    }
    pub fn versioned(data: &'a [u8]) -> Result<(u8, Self), String> {
        let mut d = Self(data);
        let ver = d.byte()?;
        Ok((ver, d))
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (bytes, rest) = self.0.split_at_checked(n).ok_or("truncated record")?;
        self.0 = rest;
        Ok(bytes)
    }
    pub fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    pub fn flag(&mut self) -> Result<bool, String> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("bad boolean".into()),
        }
    }
    pub fn num(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "invalid integer")?,
        ))
    }
    pub fn text(&mut self) -> Result<String, String> {
        let n = self.num()? as usize;
        std::str::from_utf8(self.take(n)?)
            .map(str::to_owned)
            .map_err(|e| e.to_string())
    }
    pub fn finish<T>(self, v: T) -> Result<T, String> {
        if self.0.is_empty() {
            Ok(v)
        } else {
            Err("trailing bytes".into())
        }
    }
}
