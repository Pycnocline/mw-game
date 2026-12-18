use super::{Accept, Address, Ends, Link, LinkPhase};
use crate::codec::Reader;

impl Link {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![
            1,
            self.phase as u8,
            self.accept.people as u8,
            self.accept.cargo as u8,
        ];
        for n in [
            self.target.0,
            self.open_ms,
            self.last_ms,
            self.reserved,
            self.locked,
            self.delivered,
        ] {
            b.extend(n.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let phase = match r.byte()? {
            0 => LinkPhase::Dialing,
            1 => LinkPhase::Open,
            2 => LinkPhase::Closed,
            _ => return Err("门状态无效"),
        };
        let accept = Accept {
            people: r.flag()?,
            cargo: r.flag()?,
        };
        let target = Address(r.u64()?);
        let open_ms = r.u64()?;
        let last_ms = r.u64()?;
        let reserved = r.u64()?;
        let locked = r.u64()?;
        let delivered = r.u64()?;
        r.end()?;
        let seconds = last_ms.checked_sub(open_ms).map(|d| d / 1000);
        let valid = match phase {
            LinkPhase::Dialing => {
                last_ms <= open_ms && reserved == 0 && locked == 0 && delivered == 0
            }
            LinkPhase::Open => seconds.is_some_and(|n| reserved == n + 1),
            LinkPhase::Closed => {
                locked == 0 && seconds.map_or(reserved == 0, |n| reserved == n || reserved == n + 1)
            }
        };
        if !valid || !target.valid() || (reserved == 0 && delivered != 0) {
            return Err("门进度或地址无效");
        }
        Ok(Self {
            phase,
            accept,
            target,
            open_ms,
            last_ms,
            reserved,
            locked,
            delivered,
        })
    }
}

impl Ends {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        for n in [
            self.sender_stock,
            self.in_transit,
            self.receiver_stock,
            self.receiver_free,
        ] {
            b.extend(n.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let ends = Self {
            sender_stock: r.u64()?,
            in_transit: r.u64()?,
            receiver_stock: r.u64()?,
            receiver_free: r.u64()?,
        };
        r.end()?;
        if ends.sender_stock.checked_add(ends.in_transit).is_none() {
            return Err("退货数量越界");
        }
        Ok(ends)
    }
}
