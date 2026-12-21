use super::{Lines, Mode, COLS, ROWS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cell {
    #[default]
    Empty,
    Rod,
    Moderator,
    Sink,
    /// 堆壳加固板：占一格，不发电，给堆壳加容量。
    Plating,
    /// 冷却剂缓存块：占一格，堆壳热到降功率线时一次吸走至多 600 热，之后失效。
    Coolant,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub cells: [[Cell; COLS]; ROWS],
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Rates {
    pub power_x2: u64,
    pub shell_heat_x24: i64,
    /// Full-power rate per live rod, even when the board is derated.
    pub rod_power: [[u64; COLS]; ROWS],
    pub rod_heat: [[u64; COLS]; ROWS],
    /// Heat absorbed, rounded down. Use sink_x24 to retain fractions.
    pub sink_load: [[u64; COLS]; ROWS],
    pub sink_x24: [[u64; COLS]; ROWS],
}

fn neighbors(r: usize, c: usize) -> impl Iterator<Item = (usize, usize)> {
    [
        (r.wrapping_sub(1), c),
        (r + 1, c),
        (r, c.wrapping_sub(1)),
        (r, c + 1),
    ]
    .into_iter()
    .filter(|&(x, y)| x < ROWS && y < COLS)
}

impl Layout {
    pub fn plates(&self) -> usize {
        self.cells
            .iter()
            .flatten()
            .filter(|&&c| c == Cell::Plating)
            .count()
    }
    pub fn lines(&self) -> Lines {
        Lines::for_plates(self.plates())
    }
    pub fn live_rods(&self) -> [[bool; COLS]; ROWS] {
        self.cells.map(|row| row.map(|v| v == Cell::Rod))
    }
}

pub fn rates(layout: &Layout, live: &[[bool; COLS]; ROWS], mode: Mode) -> Rates {
    let mut res = Rates::default();
    let active = |x: usize, y: usize| layout.cells[x][y] == Cell::Rod && live[x][y];
    let is_sink = |&(x, y): &(usize, usize)| layout.cells[x][y] == Cell::Sink;
    for r in 0..ROWS {
        for c in 0..COLS {
            if !active(r, c) {
                continue;
            }
            let k = neighbors(r, c).filter(|&(x, y)| active(x, y)).count() as u64;
            let m = neighbors(r, c)
                .filter(|&(x, y)| layout.cells[x][y] == Cell::Moderator)
                .count() as u64;
            res.rod_power[r][c] = 20 + 10 * k + 5 * m;
            res.rod_heat[r][c] = 12 * (1 + k);
            res.power_x2 += res.rod_power[r][c] * mode.factor();
            let heat = res.rod_heat[r][c] * 12 * mode.factor();
            let sinks = neighbors(r, c).filter(is_sink).count() as u64;
            if sinks == 0 {
                res.shell_heat_x24 += heat as i64
            }
            for (x, y) in neighbors(r, c).filter(is_sink) {
                res.sink_x24[x][y] += heat / sinks;
            }
        }
    }
    for r in 0..ROWS {
        for c in 0..COLS {
            if layout.cells[r][c] != Cell::Sink {
                continue;
            }
            let incoming = res.sink_x24[r][c];
            // Excess goes to the shell. Spare capacity cools the shell.
            res.shell_heat_x24 += incoming as i64 - 240;
            res.sink_x24[r][c] = incoming.min(240);
            res.sink_load[r][c] = res.sink_x24[r][c] / 24;
        }
    }
    res
}
