use crate::codec::{Dec, DecodeError, Enc};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switch {
    pub high: i64,
    pub low: i64,
    on: bool,
}
impl Switch {
    pub fn new(high: i64, low: i64) -> Self {
        Self {
            high,
            low,
            on: false,
        }
    }
    pub fn on(&self) -> bool {
        self.on
    }
    pub fn update(&mut self, value: i64) -> bool {
        if value >= self.high {
            self.on = true
        } else if value <= self.low {
            self.on = false
        }
        self.on
    }
    pub fn chatter_warning(&self) -> bool {
        self.low >= self.high
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(5);
        e.word(self.high as u64);
        e.word(self.low as u64);
        e.byte(self.on as u8);
        e.finish()
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 5)?;
        let high = d.word()? as i64;
        let low = d.word()? as i64;
        let on = d.flag()?;
        if low > high {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self { high, low, on })
    }
}
