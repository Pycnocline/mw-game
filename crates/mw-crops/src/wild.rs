use mw_genome::{purpose, Climate, Dec, Enc, Roller, Window};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WildDef {
    pub id: String,
    pub window: Window,
    pub regen_ms: u64,
    pub amount: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegenSpot {
    ready_at_ms: u64,
}

impl RegenSpot {
    pub fn harvest(&mut self, d: &WildDef, now_ms: u64) -> Result<u32, u64> {
        let wait = self.remaining_ms(now_ms);
        if wait != 0 {
            return Err(wait);
        }
        self.ready_at_ms = now_ms.saturating_add(d.regen_ms);
        Ok(d.amount)
    }
    pub fn remaining_ms(&self, now_ms: u64) -> u64 {
        self.ready_at_ms.saturating_sub(now_ms)
    }
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1).u64(self.ready_at_ms);
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        crate::codec::version(d)?;
        Ok(Self {
            ready_at_ms: d.u64()?,
        })
    }
}

pub fn region_plants(defs: &[WildDef], c: Climate) -> Vec<usize> {
    defs.iter()
        .enumerate()
        .filter(|(_, d)| d.window.check(c).is_ok())
        .map(|(i, _)| i)
        .collect()
}

pub fn check_starts(
    defs: &[WildDef],
    starts: &[Climate],
    need_any: &[&[&str]],
) -> Result<(), Vec<String>> {
    let gaps: Vec<_> = need_any
        .iter()
        .filter(|group| {
            !defs.iter().any(|d| {
                group.contains(&d.id.as_str()) && starts.iter().any(|&c| d.window.check(c).is_ok())
            })
        })
        .map(|group| group.join("|"))
        .collect();
    if gaps.is_empty() {
        Ok(())
    } else {
        Err(gaps)
    }
}

/// Caller supplies a nonempty list of local cultivars.
pub fn garden_draw(crops: &[u16], r: &mut dyn Roller) -> [u16; 3] {
    assert!(!crops.is_empty());
    std::array::from_fn(|i| {
        let roll = u64::from(r.next(purpose::CROPS | (8 + i as u32)));
        crops[(roll * crops.len() as u64 / 10_000) as usize]
    })
}
