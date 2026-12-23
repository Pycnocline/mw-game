//! 机器窗口解码用的读取器：逐段取字节，不够就报截断。

use crate::machine_window::OutageRow;
use crate::SideTank;
use mw_mod_storage::PumpedReadout;

pub(super) struct Reader<'a>(pub(super) &'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let (head, rest) = self.0.split_at_checked(n).ok_or("机器窗口被截断")?;
        self.0 = rest;
        Ok(head)
    }
    pub(super) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    pub(super) fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| "长度")?,
        ))
    }
    pub(super) fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "长度")?,
        ))
    }
    pub(super) fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| "长度")?,
        ))
    }
    pub(super) fn outages(&mut self) -> Result<Option<Vec<OutageRow>>, String> {
        let flag = self.u8()?;
        let n = self.u8()?;
        if flag > 1 || (flag == 0 && n != 0) || usize::from(n) > crate::outage::SHOWN {
            return Err("断电记录标记不对".into());
        }
        let mut rows = Vec::with_capacity(usize::from(n));
        for _ in 0..n {
            let age_ms = self.u64()?;
            let mut pos = [0; 3];
            for v in &mut pos {
                *v = i32::from_le_bytes(self.u32()?.to_le_bytes());
            }
            let blackout = match self.u8()? {
                0 => false,
                1 => true,
                _ => return Err("停摆原因标记不对".into()),
            };
            rows.push(OutageRow {
                age_ms,
                pos,
                blackout,
            });
        }
        Ok((flag == 1).then_some(rows))
    }
    fn flag(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("蓄能站标记不对".into()),
        }
    }
    pub(super) fn pumped(&mut self) -> Result<Option<PumpedReadout>, String> {
        if !self.flag()? {
            return Ok(None);
        }
        Ok(Some(PumpedReadout {
            formed: self.flag()?,
            head: self.u32()?,
            water: self.u64()?,
            stored_units: self.u64()?,
            max_units: self.u64()?,
            round_trip_permille: self.u64()?,
        }))
    }
    pub(super) fn str(&mut self) -> Result<String, String> {
        let n = usize::from(self.u16()?);
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "物品键不是文本".into())
    }
    pub(super) fn stacks<T>(
        &mut self,
        num: fn(&mut Self) -> Result<T, String>,
    ) -> Result<Vec<(String, T)>, String> {
        let n = usize::from(self.u16()?);
        let mut v = Vec::with_capacity(n.min(self.0.len()));
        for _ in 0..n {
            v.push((self.str()?, num(self)?));
        }
        Ok(v)
    }
    pub(super) fn tanks(&mut self) -> Result<Vec<SideTank>, String> {
        let n = self.u8()?;
        let mut rows = Vec::with_capacity(usize::from(n));
        for _ in 0..n {
            let output = match self.u8()? {
                0 => false,
                1 => true,
                _ => return Err("储罐方向标记不对".into()),
            };
            rows.push(SideTank {
                output,
                fluid: self.str()?,
                amount: self.u32()?,
                capacity: self.u32()?,
            });
        }
        Ok(rows)
    }
}
