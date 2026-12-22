//! A fixed five-by-five board. Each adjacent cell shares an edge.
mod layout;
mod preview;
mod save;
mod state;
mod steam;
pub use layout::*;
pub use preview::*;
pub use state::*;
pub use steam::SteamDraw;

pub const ROWS: usize = 5;
pub const COLS: usize = 5;
pub const SHELL_CAPACITY_MHEAT: i64 = 9_600_000;
pub const ROD_LIFE_HALF_MS: u64 = 14_400_000;

/// 每块加固板给堆壳增加的容量（毫热）。
pub const PLATING_MHEAT: i64 = 500_000;
/// 一块冷却剂缓存块一次最多吸走的热量（毫热）。
pub const COOLANT_MHEAT: i64 = 600_000;

/// 带 `plates` 块加固板时的堆壳容量（毫热）。
pub fn capacity_mheat(plates: usize) -> i64 {
    SHELL_CAPACITY_MHEAT + PLATING_MHEAT * plates as i64
}

/// 降功率、恢复、停堆、重启四条温度线，按堆壳容量的 50%、40%、80%、20% 取（单位同 `shell_x24`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lines {
    pub high: i64,
    pub low: i64,
    pub stop: i64,
    pub start: i64,
}

impl Lines {
    pub fn for_plates(plates: usize) -> Self {
        let cap = capacity_mheat(plates) * 24;
        Self {
            high: cap / 2,
            low: cap * 2 / 5,
            stop: cap * 4 / 5,
            start: cap / 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Full,
    Derated,
    Stopped,
}

impl Mode {
    fn factor(self) -> u64 {
        match self {
            Self::Full => 2,
            Self::Derated => 1,
            Self::Stopped => 0,
        }
    }
}
