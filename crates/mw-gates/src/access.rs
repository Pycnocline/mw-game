//! 远行舱和货运发射台。检查本身不扣燃料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clearance(pub u8);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessError {
    InsufficientClearance { need: u8 },
}

pub fn check_clearance(ship_level: u8, region: Clearance) -> Result<(), AccessError> {
    if ship_level < region.0 {
        Err(AccessError::InsufficientClearance { need: region.0 })
    } else {
        Ok(())
    }
}

pub fn flight_fuel(segments: u32, cargo: u32) -> u64 {
    u64::from(segments) * (40 + 10 * u64::from(cargo.div_ceil(100)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FuelCheck {
    Enough,
    ShortForReturn { missing: u64 },
    ShortForOutbound,
}

pub fn fuel_check(have: u64, out: u64, back: u64) -> FuelCheck {
    match have.checked_sub(out) {
        None => FuelCheck::ShortForOutbound,
        Some(left) if left < back => FuelCheck::ShortForReturn {
            missing: back - left,
        },
        _ => FuelCheck::Enough,
    }
}

/// 首次前往使用默认点。以后仅接受已建造且由玩家选中的信标。
pub fn landing(default: u64, beacons: &[u64], selected: Option<u64>) -> u64 {
    selected
        .filter(|id| beacons.contains(id))
        .unwrap_or(default)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launcher {
    pub period_ms: u64,
    pub capacity: u32,
}
impl Default for Launcher {
    fn default() -> Self {
        Self {
            period_ms: 600000,
            capacity: 400,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capsule {
    pub cargo: u32,
    pub fuel: u64,
    pub depart_ms: u64,
    pub arrive_ms: u64,
}

pub fn launch(l: &Launcher, cycle_index: u64, stock: u32, segments: u32) -> Option<Capsule> {
    let cargo = stock.min(l.capacity);
    if cargo == 0 || l.period_ms == 0 {
        return None;
    }
    let depart_ms = cycle_index.checked_add(1)?.checked_mul(l.period_ms)?;
    let arrive_ms = depart_ms.checked_add(u64::from(segments) * 60000)?;
    Some(Capsule {
        cargo,
        fuel: flight_fuel(segments, cargo),
        depart_ms,
        arrive_ms,
    })
}
