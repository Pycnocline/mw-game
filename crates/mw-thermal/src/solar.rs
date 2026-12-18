use crate::{bounded, Mu, Units};
pub const DAY_MS: u64 = 1_200_000;
const DAWN: u64 = 120_000;
const DUSK: u64 = 600_000;

pub fn sun_coefficient_permille(ms_in_day: u64) -> u64 {
    let t = ms_in_day % DAY_MS;
    match t {
        0..DAWN => 1000 * t / DAWN,
        DAWN..DUSK => 1000,
        DUSK..720_000 => 1000 * (720_000 - t) / DAWN,
        _ => 0,
    }
}

// Integral in units of 1/(2 * DAWN) ms. Evaluate only the partial day
// before multiplying by peak. A full day has an integral of 600,000 ms.
fn partial(peak: Units, ms: u64, rain: bool) -> u128 {
    let t = ms % DAY_MS;
    let area = match t {
        0..DAWN => t * t,
        DAWN..DUSK => (2 * t - DAWN) * DAWN,
        DUSK..720_000 => 600_000 * 2 * DAWN - (720_000 - t).pow(2),
        _ => 600_000 * 2 * DAWN,
    };
    u128::from(area) * u128::from(peak) * if rain { 2 } else { 5 } / u128::from(10 * DAWN)
}

pub fn solar_energy_mu(peak: Units, from_ms: u64, to_ms: u64, rain: bool) -> Mu {
    if to_ms <= from_ms {
        return 0;
    }
    let days = to_ms / DAY_MS - from_ms / DAY_MS;
    let day = if rain { 240_000 } else { 600_000 };
    let full = u128::from(days) * u128::from(peak) * day;
    bounded(full + partial(peak, to_ms, rain) - partial(peak, from_ms, rain))
}

/// Conservative whole-milliunit capacity and stock at dawn for a clear day.
/// An unsustainable repeating load returns (u64::MAX, u64::MAX).
pub fn storage_for_constant_load(peak: Units, load: Units) -> (u64, u64) {
    if load == 0 {
        return (0, 0);
    }
    if load > peak / 2 {
        return (u64::MAX, u64::MAX);
    }
    let p = u128::from(peak);
    let l = u128::from(load);
    // One triangular deficit at each shoulder of the day.
    let over = |ms: u128| {
        let q = l * ms;
        q / p * l + ((q % p) * l).div_ceil(p)
    };
    (bounded(480_000 * l + over(120_000)), bounded(over(60_000)))
}
