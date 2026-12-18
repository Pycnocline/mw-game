//! Each machine binds its own tag and format version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Version,
    Truncated,
    Invalid,
    Trailing,
}

pub(crate) struct Enc(Vec<u8>);
impl Enc {
    pub fn new(tag: u8) -> Self {
        Self(vec![1, tag])
    }
    pub fn byte(&mut self, v: u8) {
        self.0.push(v)
    }
    pub fn word(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes())
    }
    pub fn finish(self) -> Vec<u8> {
        self.0
    }
}

pub(crate) struct Dec<'a>(&'a [u8]);
impl<'a> Dec<'a> {
    pub fn new(bytes: &'a [u8], tag: u8) -> Result<Self, DecodeError> {
        let mut d = Self(bytes);
        if d.byte()? != 1 {
            return Err(DecodeError::Version);
        }
        if d.byte()? != tag {
            return Err(DecodeError::Invalid);
        }
        Ok(d)
    }
    pub fn byte(&mut self) -> Result<u8, DecodeError> {
        let (&v, rest) = self.0.split_first().ok_or(DecodeError::Truncated)?;
        self.0 = rest;
        Ok(v)
    }
    pub fn flag(&mut self) -> Result<bool, DecodeError> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(DecodeError::Invalid),
        }
    }
    pub fn word(&mut self) -> Result<u64, DecodeError> {
        let (v, rest) = self
            .0
            .split_first_chunk::<8>()
            .ok_or(DecodeError::Truncated)?;
        self.0 = rest;
        Ok(u64::from_le_bytes(*v))
    }
    pub fn finish(self) -> Result<(), DecodeError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(DecodeError::Trailing)
        }
    }
}
