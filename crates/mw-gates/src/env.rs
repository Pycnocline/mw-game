//! 防护服、设备适配和密封舱。所有时间均按游戏毫秒计。
use crate::codec::Reader;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temp {
    Cold,
    Mild,
    Hot,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressure {
    None,
    Thin,
    Normal,
    Thick,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Env {
    pub temp: Temp,
    pub pressure: Pressure,
    pub radiation: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Suit {
    pub insulation: bool,
    pub seal: bool,
    pub shield: u8,
}

pub const FIELD_SHIELD_LIMIT: u8 = 1;

pub fn unprotected(env: &Env, s: &Suit) -> u32 {
    u32::from(env.temp != Temp::Mild && !s.insulation)
        + u32::from(env.pressure != Pressure::Normal && !s.seal)
        + u32::from(env.radiation.saturating_sub(s.shield))
}

pub fn drain_per_s(env: &Env, s: &Suit) -> u32 {
    1 + unprotected(env, s)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Outdoors,
    Shelter,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaEvent {
    None,
    Recalled { at_ms: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quota {
    milli: u64,
    elapsed: u64,
}

impl Quota {
    const CAP: u64 = 600000;
    pub fn full() -> Self {
        Self {
            milli: Self::CAP,
            elapsed: 0,
        }
    }
    pub fn units(&self) -> u64 {
        self.milli / 1000
    }
    pub fn milli_units(&self) -> u64 {
        self.milli
    }

    /// 送回时刻从首次推进起算。额度为零时不重复触发；切换到庇护处后开始恢复。
    pub fn step(&mut self, env: &Env, s: &Suit, place: Place, dt_ms: u64) -> QuotaEvent {
        let start = self.elapsed;
        self.elapsed = self.elapsed.saturating_add(dt_ms);
        match place {
            Place::Shelter => {
                self.milli = self
                    .milli
                    .saturating_add(dt_ms.saturating_mul(20))
                    .min(Self::CAP);
            }
            Place::Outdoors if self.milli > 0 => {
                let rate = u64::from(drain_per_s(env, s));
                let needed = self.milli.div_ceil(rate);
                if dt_ms >= needed {
                    self.milli = 0;
                    return QuotaEvent::Recalled {
                        at_ms: start.saturating_add(needed),
                    };
                }
                self.milli -= dt_ms * rate;
            }
            Place::Outdoors => {}
        }
        QuotaEvent::None
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        b.extend(self.milli.to_le_bytes());
        b.extend(self.elapsed.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let milli = r.u64()?;
        let elapsed = r.u64()?;
        r.end()?;
        if milli > Self::CAP {
            return Err("防护额度超过上限");
        }
        Ok(Self { milli, elapsed })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Insulation,
    Seal,
    Shield(u8),
}

pub fn fit_check(
    env: &Env,
    fitted_insulation: bool,
    fitted_seal: bool,
    fitted_shield: u8,
    in_cabin: bool,
) -> Vec<Missing> {
    let mut missing = vec![];
    if !in_cabin {
        if env.temp != Temp::Mild && !fitted_insulation {
            missing.push(Missing::Insulation);
        }
        if env.pressure != Pressure::Normal && !fitted_seal {
            missing.push(Missing::Seal);
        }
    }
    if fitted_shield < env.radiation {
        missing.push(Missing::Shield(env.radiation - fitted_shield));
    }
    missing
}

pub fn gas_per_min(volume_cells: u32) -> u32 {
    volume_cells.div_ceil(100)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cabin {
    volume_cells: u32,
    sealed: bool,
    // 累计分子：每 60 个计数是一毫份。跨拆墙、恢复和存档保留余数。
    weighted_ms: u128,
}

impl Cabin {
    pub fn new(volume_cells: u32) -> Self {
        Self {
            volume_cells,
            sealed: false,
            weighted_ms: 0,
        }
    }
    pub fn sealed(&self) -> bool {
        self.sealed
    }
    pub fn step(&mut self, sealed: bool, dt_ms: u64) {
        self.sealed = sealed;
        if sealed {
            let cost = u128::from(gas_per_min(self.volume_cells)) * u128::from(dt_ms);
            self.weighted_ms = self.weighted_ms.saturating_add(cost);
        }
    }
    pub fn consumed_units(&self) -> u64 {
        u64::try_from(self.weighted_ms / 60000).unwrap_or(u64::MAX)
    }
    pub fn consumed_milli(&self) -> u128 {
        self.weighted_ms / 60
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.sealed as u8];
        b.extend(self.volume_cells.to_le_bytes());
        b.extend(self.weighted_ms.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let sealed = r.flag()?;
        let volume_cells = r.u32()?;
        let weighted_ms = r.u128()?;
        r.end()?;
        Ok(Self {
            volume_cells,
            sealed,
            weighted_ms,
        })
    }
}
