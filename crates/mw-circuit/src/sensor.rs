//! 传感器：按游戏时间或周围情况送出信号的方块。
//!
//! 时钟只看电路自己走到第几步，推进快慢不影响结果。其余几种看宿主在推进前报来的 [`Senses`]。

use crate::piece::Piece;
use crate::site::{Site, STEP_MS};
use mw_signal::{Cell, MAX_LEVEL};

/// 玩家感应器的半径，单位格（暂定值）。
pub const PLAYER_RADIUS: i64 = 8;
/// 生物探测器的半径，单位格。
pub const MOB_RADIUS: i64 = 24;
/// 时钟每个周期开头送出信号的步数。长过机器端口的取样间隔，机器才看得到（暂定值）。
pub const PULSE_STEPS: u64 = 6;
/// 时钟可选的周期秒数，右键依次换。
const CLOCK_SECONDS: [u8; 6] = [1, 2, 5, 10, 30, 60];

/// 宿主报给传感器的现状。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Senses {
    /// 现在是夜里。
    pub night: bool,
    /// 月相，0 到 7。
    pub moon: u8,
    /// 各个玩家所在的格子。
    pub players: Vec<Cell>,
    /// 各个敌怪所在的格子。
    pub mobs: Vec<Cell>,
}

/// 传感器的种类与设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sensor {
    /// 日照：默认白天有信号，翻转后夜里有。
    Daylight {
        /// 是否翻转。
        inverted: bool,
    },
    /// 月相：强度 1 到 8。
    Moon,
    /// 附近有玩家。
    Player,
    /// 附近有敌怪。
    Mob,
    /// 定时脉冲，内容是周期秒数的下标。
    Clock(u8),
}

impl Sensor {
    /// 全部种类与设置，以及对应的方块短名。每种的第一项是放下时的样子。
    pub(crate) const ALL: [(Self, &'static str); 11] = [
        (Self::Daylight { inverted: false }, "daylight_sensor"),
        (
            Self::Daylight { inverted: true },
            "daylight_sensor_inverted",
        ),
        (Self::Moon, "moon_sensor"),
        (Self::Player, "player_sensor"),
        (Self::Mob, "mob_sensor"),
        (Self::Clock(0), "clock_block"),
        (Self::Clock(1), "clock_block_2"),
        (Self::Clock(2), "clock_block_5"),
        (Self::Clock(3), "clock_block_10"),
        (Self::Clock(4), "clock_block_30"),
        (Self::Clock(5), "clock_block_60"),
    ];

    /// 这一种放下时的样子，各种设置共用它的贴图。
    pub(crate) fn base(self) -> Self {
        match self {
            Self::Daylight { .. } => Self::Daylight { inverted: false },
            Self::Clock(_) => Self::Clock(0),
            other => other,
        }
    }

    /// 右键换到的下一种设置，没有设置的返回 `None`。
    pub(crate) fn cycled(self) -> Option<Self> {
        match self {
            Self::Daylight { inverted } => Some(Self::Daylight {
                inverted: !inverted,
            }),
            Self::Clock(i) => Some(Self::Clock((i + 1) % CLOCK_SECONDS.len() as u8)),
            _ => None,
        }
    }

    /// 在第 `step` 步该送出的强度。
    fn level(self, at: Cell, senses: &Senses, step: u64) -> u8 {
        let near = |all: &[Cell], radius: i64| {
            all.iter().any(|c| {
                let d = [0, 1, 2].map(|k| i64::from(c[k]) - i64::from(at[k]));
                d.iter().map(|v| v.saturating_mul(*v)).sum::<i64>() <= radius * radius
            })
        };
        let on = match self {
            Self::Daylight { inverted } => senses.night == inverted,
            Self::Moon => return senses.moon % 8 + 1,
            Self::Player => near(&senses.players, PLAYER_RADIUS),
            Self::Mob => near(&senses.mobs, MOB_RADIUS),
            Self::Clock(i) => {
                let secs = CLOCK_SECONDS[usize::from(i) % CLOCK_SECONDS.len()];
                step % (u64::from(secs) * 1000 / STEP_MS) < PULSE_STEPS
            }
        };
        if on {
            MAX_LEVEL
        } else {
            0
        }
    }
}

impl Site {
    /// 报告传感器看得到的现状，在 [`Site::advance`] 之前调用。没报过时按白天、四周无人算。
    pub fn sense(&mut self, senses: Senses) {
        if self.senses == senses {
            return;
        }
        self.senses = senses;
        for cell in self.sensor_cells(|s| !matches!(s, Sensor::Clock(_))) {
            self.refresh_source(cell, false);
        }
    }

    /// 走到第 `step` 步时各个时钟的通断。
    pub(crate) fn tick_clocks(&mut self, step: u64) {
        if self.clocks.is_empty() {
            return;
        }
        let cells: Vec<Cell> = self.clocks.iter().copied().collect();
        for cell in cells {
            if let Some(level) = self.sensor_level(cell, step) {
                if level != self.circuit.level(cell) {
                    self.circuit.set_source(cell, level);
                }
            }
        }
    }

    /// `cell` 上的传感器在第 `step` 步该送出的强度，那一格不是传感器时为 `None`。
    pub(crate) fn sensor_level(&self, cell: Cell, step: u64) -> Option<u8> {
        match self.shown.get(&cell)?.piece {
            Piece::Sensor(s) => Some(s.level(cell, &self.senses, step)),
            _ => None,
        }
    }

    fn sensor_cells(&self, keep: impl Fn(Sensor) -> bool) -> Vec<Cell> {
        let mut cells: Vec<Cell> = self
            .shown
            .iter()
            .filter(|(_, s)| matches!(s.piece, Piece::Sensor(x) if keep(x)))
            .map(|(&c, _)| c)
            .collect();
        cells.sort_unstable();
        cells
    }
}
