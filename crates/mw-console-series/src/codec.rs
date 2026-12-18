use super::{Bucket, Series, SeriesError, KEEP, WIDTH};
use SeriesError::{Corrupt, Version};

fn checksum(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
fn take<const N: usize>(data: &mut &[u8]) -> Result<[u8; N], SeriesError> {
    let Some((field, rest)) = data.split_first_chunk::<N>() else {
        return Err(Corrupt);
    };
    *data = rest;
    Ok(*field)
}
impl Series {
    /// Version, last timestamp, and three count-prefixed arrays of 44-byte buckets.
    /// Absence of the timestamp is implied by three empty arrays. All fields are little-endian.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![1];
        out.extend(self.last_ms.unwrap_or_default().to_le_bytes());
        for level in &self.levels {
            out.extend((level.len() as u16).to_le_bytes());
            for b in level {
                out.extend(b.start_ms.to_le_bytes());
                out.extend(b.count.to_le_bytes());
                for x in [b.sum, b.min, b.max, b.last] {
                    out.extend(x.to_le_bytes());
                }
            }
        }
        out.extend(checksum(&out).to_le_bytes());
        out
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, SeriesError> {
        match bytes.first() {
            None => return Err(Corrupt),
            Some(1) => {}
            _ => return Err(Version),
        }
        let Some((mut data, check)) = bytes.split_last_chunk::<8>() else {
            return Err(Corrupt);
        };
        if checksum(data) != u64::from_le_bytes(*check) {
            return Err(Corrupt);
        }
        take::<1>(&mut data)?;
        let last_ms = u64::from_le_bytes(take(&mut data)?);
        let mut series = Series::new();
        let mut last_value = None;
        for (i, level) in series.levels.iter_mut().enumerate() {
            let len = usize::from(u16::from_le_bytes(take(&mut data)?));
            if len > KEEP[i] || i > 0 && series.last_ms.is_some() != (len > 0) {
                return Err(Corrupt);
            }
            for _ in 0..len {
                let b = Bucket {
                    start_ms: u64::from_le_bytes(take(&mut data)?),
                    count: u32::from_le_bytes(take(&mut data)?),
                    sum: i64::from_le_bytes(take(&mut data)?),
                    min: i64::from_le_bytes(take(&mut data)?),
                    max: i64::from_le_bytes(take(&mut data)?),
                    last: i64::from_le_bytes(take(&mut data)?),
                };
                if b.start_ms % WIDTH[i] != 0
                    || b.count == 0
                    || !(b.min..=b.max).contains(&b.last)
                    || b.count == 1 && (b.min != b.max || b.sum != b.last)
                    || level.back().is_some_and(|p| p.start_ms >= b.start_ms)
                {
                    return Err(Corrupt);
                }
                level.push_back(b);
            }
            if let Some(b) = level.back() {
                if b.start_ms != last_ms / WIDTH[i] * WIDTH[i]
                    || last_value.is_some_and(|v| v != b.last)
                {
                    return Err(Corrupt);
                }
                series.last_ms = Some(last_ms);
                last_value = Some(b.last);
            }
        }
        if !data.is_empty() || series.last_ms.is_none() && last_ms != 0 {
            return Err(Corrupt);
        }
        Ok(series)
    }
}
