//! Dispatch console limits.

/// Items the console moves per one-second window.
pub const DISPATCH_ITEMS_PER_S: u32 = 128;
/// Millilitres the console moves per one-second window.
pub const DISPATCH_FLUID_ML_PER_S: u32 = 16_000;
/// Longest dispatch line, in cells.
pub const LINE_MAX_CELLS: u32 = 64;
/// Taps one console commands.
pub const TAPS_MAX: usize = 16;

/// Whether a dispatch line of `cells` cells is allowed.
pub fn line_length_ok(cells: u32) -> bool {
    cells <= LINE_MAX_CELLS
}

/// Per-second budget of a console. Windows are the whole seconds of game time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DispatchBudget {
    window: u64,
    items: u32,
    fluid_ml: u32,
}

impl DispatchBudget {
    fn roll(&mut self, now_ms: u64) {
        let w = now_ms / 1_000;
        if w != self.window {
            *self = Self {
                window: w,
                ..Self::default()
            };
        }
    }

    /// Grants up to `want` items in the window containing `now_ms`.
    pub fn take_items(&mut self, now_ms: u64, want: u32) -> u32 {
        self.roll(now_ms);
        let n = want.min(DISPATCH_ITEMS_PER_S - self.items);
        self.items += n;
        n
    }

    /// Grants up to `want` millilitres in the window containing `now_ms`.
    pub fn take_fluid(&mut self, now_ms: u64, want: u32) -> u32 {
        self.roll(now_ms);
        let n = want.min(DISPATCH_FLUID_ML_PER_S - self.fluid_ml);
        self.fluid_ml += n;
        n
    }
}

/// A console and the taps it commands.
#[derive(Clone, Debug, Default)]
pub struct Console {
    taps: Vec<String>,
}

impl Console {
    /// Names a new tap. A seventeenth tap or a repeated name is refused.
    pub fn add_tap(&mut self, name: &str) -> bool {
        if self.taps.len() >= TAPS_MAX || self.taps.iter().any(|t| t == name) {
            return false;
        }
        self.taps.push(name.to_owned());
        true
    }

    /// Number of taps.
    pub fn taps(&self) -> usize {
        self.taps.len()
    }
}
