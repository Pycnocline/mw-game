//! 每个维度记着自己这一端的远行站点：本土是上次起航的控制台，外域是返航信标和货运发射台。

use crate::freight::Freight;

/// 状态域名。
pub const DOMAIN: &str = "voyage";

/// 一个维度这一端的站点。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Station {
    /// 控制台或信标的位置。
    pub site: Option<[i32; 3]>,
    /// 刚飞到、信标还没放下。
    pub beacon_due: bool,
    /// 货运发射台控制台的位置。
    pub port: Option<[i32; 3]>,
    /// 发射台的账。
    pub freight: Freight,
}

impl Station {
    /// 没有任何可存的内容。
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// 编成字节：版本、标志、站点与发射台坐标（小端）、货运账。
    pub fn encode(&self) -> Vec<u8> {
        let flags = u8::from(self.site.is_some())
            | (u8::from(self.beacon_due) << 1)
            | (u8::from(self.port.is_some()) << 2);
        let mut out = vec![2, flags];
        for v in [self.site, self.port]
            .into_iter()
            .flat_map(Option::unwrap_or_default)
        {
            out.extend(v.to_le_bytes());
        }
        self.freight.encode(&mut out);
        out
    }

    /// 读回 [`Self::encode`] 的字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let [2, flags, rest @ ..] = bytes else {
            return Err("远行站点记录版本不认得".into());
        };
        if *flags > 7 {
            return Err("远行站点记录标志不对".into());
        }
        let mut r = Reader(rest);
        let mut at = [[0; 3]; 2];
        for v in at.iter_mut().flatten() {
            *v = r.u32()? as i32;
        }
        let freight = Freight::decode(&mut r)?;
        if !r.0.is_empty() {
            return Err("远行站点记录长度不对".into());
        }
        Ok(Self {
            site: (flags & 1 != 0).then_some(at[0]),
            beacon_due: flags & 2 != 0,
            port: (flags & 4 != 0).then_some(at[1]),
            freight,
        })
    }
}

/// 从记录里顺序读小端整数。
pub(crate) struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (head, rest) = self
            .0
            .split_first_chunk::<N>()
            .ok_or("远行站点记录截断了")?;
        self.0 = rest;
        Ok(*head)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take::<1>()?[0])
    }

    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_rejects_junk() {
        let mut busy = Station {
            site: Some([-3, 70, 9]),
            beacon_due: true,
            port: Some([1, 2, -3]),
            ..Station::default()
        };
        busy.freight.set_drills(5, 2);
        busy.freight.advance(1_000_000, 2, |_| true);
        assert!(!busy.freight.pods.is_empty());
        for s in [Station::default(), busy] {
            assert_eq!(Station::decode(&s.encode()), Ok(s));
        }
        assert!(Station::decode(&[1, 0]).is_err());
        assert!(Station::decode(&[2, 0, 0]).is_err());
    }
}
