//! Beam cavity: beam energy rises while the accelerator runs, the regulator
//! switches it on and off between two thresholds, and progress only advances
//! while the energy is inside the window. Energy is kept in thousandths so that
//! per-second rates are exact at any step size.

/// Accelerator rates per second. Tier 1 is 50 net beam energy for 30 power;
/// higher tiers are faster and not yet given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accelerator {
    /// Net beam energy added per second.
    pub net_per_s: u64,
    /// Power drawn per second.
    pub power_per_s: u64,
}

impl Accelerator {
    /// The tier 1 accelerator.
    pub const T1: Accelerator = Accelerator {
        net_per_s: 50,
        power_per_s: 30,
    };
}

/// Built-in regulator: on at or below `lower`, off at or above `upper`, and
/// unchanged between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Regulator {
    lower: u64,
    upper: u64,
}

impl Regulator {
    /// Thresholds in beam energy; `None` unless `lower < upper`.
    pub fn new(lower: u64, upper: u64) -> Option<Self> {
        (lower < upper).then_some(Self { lower, upper })
    }

    /// The switch state after seeing `energy`, given the state before.
    pub fn next(&self, energy: u64, on: bool) -> bool {
        if energy <= self.lower {
            true
        } else if energy >= self.upper {
            false
        } else {
            on
        }
    }
}

/// A beam cavity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cavity {
    accel: Accelerator,
    regulator: Option<Regulator>,
    window: (u64, u64),
    energy_milli: u64,
    power_milli: u64,
    progress_ms: u64,
    on: bool,
}

impl Cavity {
    /// A cavity at energy 0 whose process needs energy in `window` (inclusive).
    /// With no regulator the accelerator stays on.
    pub fn new(accel: Accelerator, regulator: Option<Regulator>, window: (u64, u64)) -> Self {
        Self {
            accel,
            regulator,
            window,
            energy_milli: 0,
            power_milli: 0,
            progress_ms: 0,
            on: true,
        }
    }

    /// Whole beam energy now.
    pub fn energy(&self) -> u64 {
        self.energy_milli / 1000
    }

    /// Whole power units drawn so far.
    pub fn power_used(&self) -> u64 {
        self.power_milli / 1000
    }

    /// Game milliseconds the process has advanced.
    pub fn progress_ms(&self) -> u64 {
        self.progress_ms
    }

    /// Whether the accelerator is on.
    pub fn accelerating(&self) -> bool {
        self.on
    }

    /// Advances `ms` game milliseconds, one at a time, so that the result does
    /// not depend on how the caller splits the time.
    pub fn advance(&mut self, ms: u64) {
        for _ in 0..ms {
            let e = self.energy();
            if let Some(r) = self.regulator {
                self.on = r.next(e, self.on);
            }
            if (self.window.0..=self.window.1).contains(&e) {
                self.progress_ms += 1;
            }
            if self.on {
                self.energy_milli += self.accel.net_per_s;
                self.power_milli += self.accel.power_per_s;
            }
        }
    }
}
