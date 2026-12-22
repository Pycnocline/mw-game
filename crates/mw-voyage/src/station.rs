//! 每个维度记着自己这一端的远行站点：本土是上次起航的控制台，外域是返航信标。

/// 状态域名。
pub const DOMAIN: &str = "voyage";

/// 一个维度这一端的站点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Station {
    /// 控制台或信标的位置。
    pub site: Option<[i32; 3]>,
    /// 刚飞到、信标还没放下。
    pub beacon_due: bool,
}

impl Station {
    /// 没有任何可存的内容。
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// 编成字节：版本、标志、三个小端坐标。
    pub fn encode(&self) -> Vec<u8> {
        let flags = u8::from(self.site.is_some()) | (u8::from(self.beacon_due) << 1);
        let mut out = vec![1, flags];
        for v in self.site.unwrap_or_default() {
            out.extend(v.to_le_bytes());
        }
        out
    }

    /// 读回 [`Self::encode`] 的字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let [1, flags, rest @ ..] = bytes else {
            return Err("远行站点记录版本不认得".into());
        };
        if rest.len() != 12 || *flags > 3 {
            return Err("远行站点记录长度或标志不对".into());
        }
        let mut at = [0; 3];
        for (v, chunk) in at.iter_mut().zip(rest.chunks_exact(4)) {
            *v = i32::from_le_bytes(chunk.try_into().map_err(|_| "远行站点坐标损坏")?);
        }
        Ok(Self {
            site: (flags & 1 != 0).then_some(at),
            beacon_due: flags & 2 != 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_rejects_junk() {
        for s in [
            Station::default(),
            Station {
                site: Some([-3, 70, 9]),
                beacon_due: true,
            },
        ] {
            assert_eq!(Station::decode(&s.encode()), Ok(s));
        }
        assert!(Station::decode(&[2, 0]).is_err());
        assert!(Station::decode(&[1, 0, 0]).is_err());
    }
}
