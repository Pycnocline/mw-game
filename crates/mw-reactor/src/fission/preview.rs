use super::{rates, Layout, Mode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub power: u64,
    /// Positive net heat entering the shell per second at full power.
    pub heat_in: u64,
    pub cycle: Option<Cycle>,
    pub avg_power_x100: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cycle {
    pub full_ms: u64,
    pub derated_ms: u64,
}

pub fn preview(layout: &Layout) -> Preview {
    let live = layout.live_rods();
    let full = rates(layout, &live, Mode::Full);
    let power = full.power_x2 / 2;
    let heat = full.shell_heat_x24;
    let mut p = Preview {
        power,
        heat_in: heat.max(0) as u64 / 24,
        cycle: None,
        avg_power_x100: power * 100,
    };
    if heat <= 0 {
        return p;
    }
    let half = rates(layout, &live, Mode::Derated).shell_heat_x24;
    if half < 0 {
        // The first excursion from the recovery threshold includes the
        // full-power overshoot. Later excursions may differ by one ms.
        let full_ms = ((layout.lines().high - layout.lines().low) as u64).div_ceil(heat as u64);
        let derated_ms = (full_ms * heat as u64).div_ceil(half.unsigned_abs());
        p.cycle = Some(Cycle {
            full_ms,
            derated_ms,
        });
    }
    // In steady state the long-term mean heat equals total cooling, even
    // when there is an intervening shutdown. No cooling means zero duty.
    let gross = (2 * (heat - half)) as u64;
    let cooling = gross - heat as u64;
    p.avg_power_x100 = (power * 100 * cooling + gross / 2) / gross;
    p
}
