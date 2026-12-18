use crate::{elite::AFFIXES, AngerBoard, Elite, Fighter, Hound, Shield, Turret, TurretStatus};

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Result<Self, String> {
        let mut r = Self(b);
        if r.byte()? != 1 {
            return Err("unknown combat record version".into());
        }
        Ok(r)
    }
    fn fixed<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (head, rest) = self
            .0
            .split_at_checked(N)
            .ok_or("truncated combat record")?;
        self.0 = rest;
        head.try_into().map_err(|_| "invalid size".into())
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.fixed::<1>()?[0])
    }
    fn flag(&mut self) -> Result<bool, String> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("invalid flag".into()),
        }
    }
    fn num(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.fixed()?))
    }
    fn wide(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.fixed()?))
    }
    fn end<T>(self, value: T) -> Result<T, String> {
        if self.0.is_empty() {
            Ok(value)
        } else {
            Err("trailing combat data".into())
        }
    }
}
impl Shield {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        b.extend(self.max.to_le_bytes());
        b.extend(self.value.to_le_bytes());
        b.push(self.raised.into());
        b.extend(self.lowered_at_ms.to_le_bytes());
        b.push(self.needs_release.into());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(b)?;
        let s = Self {
            max: r.num()?,
            value: r.num()?,
            raised: r.flag()?,
            lowered_at_ms: r.wide()?,
            needs_release: r.flag()?,
        };
        if s.value > s.max || (s.raised && (s.needs_release || s.value < crate::BLOCK_COST)) {
            return Err("invalid shield".into());
        }
        r.end(s)
    }
}
impl Hound {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.feeds];
        b.extend(self.down_until.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(b)?;
        let h = Self {
            feeds: r.byte()?,
            down_until: r.wide()?,
        };
        if h.feeds > 3 {
            return Err("invalid hound".into());
        }
        r.end(h)
    }
}
impl AngerBoard {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        b.extend((self.until.len() as u32).to_le_bytes());
        for (id, end) in &self.until {
            b.extend(id.to_le_bytes());
            b.extend(end.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(b)?;
        let mut board = Self::default();
        for _ in 0..r.num()? {
            if board.until.insert(r.wide()?, r.wide()?).is_some() {
                return Err("duplicate guard".into());
            }
        }
        r.end(board)
    }
}
impl Turret {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.tier];
        b.extend(self.energy.to_le_bytes());
        b.extend(self.capacity.to_le_bytes());
        b.extend(self.cooldown_ms.to_le_bytes());
        b.push(match self.status {
            TurretStatus::Idle => 0,
            TurretStatus::Firing => 1,
            TurretStatus::NoPower => 2,
        });
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(b)?;
        let tier = r.byte()?;
        let energy = r.num()?;
        let capacity = r.num()?;
        let cooldown_ms = r.wide()?;
        let status = match r.byte()? {
            0 => TurretStatus::Idle,
            1 => TurretStatus::Firing,
            2 => TurretStatus::NoPower,
            _ => return Err("invalid status".into()),
        };
        if !matches!(tier, 1 | 2) || energy > capacity || cooldown_ms >= 1000 {
            return Err("invalid turret".into());
        }
        r.end(Self {
            tier,
            energy,
            capacity,
            cooldown_ms,
            status,
        })
    }
}
impl Fighter {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        for n in [self.hp, self.max_hp, self.regen_per_s] {
            b.extend(n.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(b)?;
        let v = Self {
            hp: r.num()?,
            max_hp: r.num()?,
            regen_per_s: r.num()?,
        };
        if v.hp > v.max_hp {
            return Err("invalid fighter".into());
        }
        r.end(v)
    }
}
impl Elite {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.affixes.len() as u8];
        for a in &self.affixes {
            b.push(AFFIXES.iter().position(|x| x == a).unwrap() as u8);
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(b)?;
        let n = r.byte()?;
        if !(1..=2).contains(&n) {
            return Err("invalid affix count".into());
        }
        let mut affixes = Vec::new();
        for _ in 0..n {
            let a = *AFFIXES.get(r.byte()? as usize).ok_or("invalid affix")?;
            if affixes.contains(&a) {
                return Err("duplicate affix".into());
            }
            affixes.push(a);
        }
        r.end(Self { affixes })
    }
}
