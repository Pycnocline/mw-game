use crate::{DecodeError, Stat, Units};
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meter {
    pub stat: Stat,
    pub last_power: Units,
}
impl Meter {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn record(&mut self, dt_ms: u64, power: Units) {
        if dt_ms != 0 {
            self.stat.record(dt_ms, power);
            self.last_power = power;
        }
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, 7];
        b.extend(self.last_power.to_le_bytes());
        b.extend(self.stat.encode());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let (header, rest) = b.split_first_chunk::<10>().ok_or(DecodeError::Truncated)?;
        if header[0] != 1 {
            return Err(DecodeError::Version);
        }
        if header[1] != 7 {
            return Err(DecodeError::Invalid);
        }
        let last_power =
            u64::from_le_bytes(header[2..].try_into().map_err(|_| DecodeError::Invalid)?);
        let stat = Stat::decode(rest)?;
        Ok(Self { stat, last_power })
    }
}
