use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Core {
    pub(super) layout: Layout,
    pub(super) life: [[u64; COLS]; ROWS],
    pub(super) mode: Mode,
    pub(super) manual_stop: bool,
    pub(super) shell_x24: i64,
    pub(super) half_mu: bool,
    /// 已失效的冷却剂缓存块，按 `行 * COLS + 列` 一位一格。
    pub(super) spent_coolant: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub energy_mu: u64,
    pub mode: Mode,
    pub events: Vec<Event>,
    /// Cooling left unused because heat cannot go below zero.
    pub discarded_cooling_x24: u128,
    /// 蒸汽口从堆壳取走的热（1/24 毫热）。
    pub steam_heat_x24: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Derated,
    Recovered,
    Stopped,
    Restarted,
    RodSpent { row: u8, col: u8 },
    NoCooling,
}

impl Core {
    /// Placed rods start fresh. A spent rod occupies its cell until removed.
    pub fn new(layout: Layout) -> Self {
        let life = layout
            .cells
            .map(|row| row.map(|c| if c == Cell::Rod { ROD_LIFE_HALF_MS } else { 0 }));
        Self {
            layout,
            life,
            mode: Mode::Full,
            manual_stop: false,
            shell_x24: 0,
            half_mu: false,
            spent_coolant: 0,
        }
    }

    pub fn load_rod(&mut self, row: usize, col: usize, life_half_ms: u64) {
        if row >= ROWS || col >= COLS || life_half_ms > ROD_LIFE_HALF_MS {
            return;
        }
        if matches!(self.layout.cells[row][col], Cell::Empty | Cell::Rod) {
            self.layout.cells[row][col] = Cell::Rod;
            self.life[row][col] = life_half_ms;
        }
    }

    /// 把堆芯井的一格换成 `cell`。放燃料棒时：格里原来不是燃料棒，或 `fresh`（玩家刚把这格重放过），
    /// 就装一根全新的；原样还是燃料棒且没重放就保留寿命（含耗尽的）。别的方块清掉这格的寿命。
    pub fn place(&mut self, row: usize, col: usize, cell: Cell, fresh: bool) {
        if row >= ROWS || col >= COLS {
            return;
        }
        let was_rod = self.layout.cells[row][col] == Cell::Rod;
        // 缓存块重放或换成别的方块后重新可用。
        if cell != Cell::Coolant || self.layout.cells[row][col] != Cell::Coolant || fresh {
            self.spent_coolant &= !bit(row, col);
        }
        self.layout.cells[row][col] = cell;
        if cell != Cell::Rod {
            self.life[row][col] = 0;
        } else if !was_rod || fresh {
            self.life[row][col] = ROD_LIFE_HALF_MS;
        }
        // 加固板数量变了，堆壳容量与四条温度线跟着变：把热量夹回容量，模式追到新的线上。
        self.shell_x24 = self
            .shell_x24
            .min(capacity_mheat(self.layout.plates()) * 24);
        let mut dropped = Vec::new();
        for _ in 0..3 {
            self.transition(&mut dropped);
        }
    }

    pub fn take_spent(&mut self, row: usize, col: usize) -> bool {
        if row >= ROWS
            || col >= COLS
            || self.layout.cells[row][col] != Cell::Rod
            || self.life[row][col] != 0
        {
            return false;
        }
        self.layout.cells[row][col] = Cell::Empty;
        true
    }

    pub fn set_manual_stop(&mut self, stop: bool) {
        if self.manual_stop == stop {
            return;
        }
        self.manual_stop = stop;
        self.mode = if stop || self.shell_x24 >= self.layout.lines().stop {
            Mode::Stopped
        } else if self.shell_x24 >= self.layout.lines().high {
            Mode::Derated
        } else {
            Mode::Full
        };
    }

    /// 这一格是不是已经吸满失效的冷却剂缓存块。
    pub fn coolant_spent(&self, row: usize, col: usize) -> bool {
        row < ROWS && col < COLS && self.spent_coolant & bit(row, col) != 0
    }

    /// 堆壳热到降功率线时，按行列顺序用掉还没失效的缓存块，直到热量回到线下。
    fn absorb_coolant(&mut self) {
        let high = self.layout.lines().high;
        for row in 0..ROWS {
            for col in 0..COLS {
                if self.shell_x24 < high {
                    return;
                }
                if self.layout.cells[row][col] == Cell::Coolant && !self.coolant_spent(row, col) {
                    self.shell_x24 = (self.shell_x24 - COOLANT_MHEAT * 24).max(0);
                    self.spent_coolant |= bit(row, col);
                }
            }
        }
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn shell_mheat(&self) -> i64 {
        self.shell_x24 / 24
    }
    pub fn shell_x24(&self) -> i64 {
        self.shell_x24
    }
    pub fn layout(&self) -> &Layout {
        &self.layout
    }
    pub fn life_half_ms(&self, row: usize, col: usize) -> Option<u64> {
        self.life.get(row)?.get(col).copied()
    }
    pub fn current_rates(&self) -> Rates {
        rates(
            &self.layout,
            &self.life.map(|row| row.map(|x| x > 0)),
            self.mode,
        )
    }

    /// `heat` 是每毫秒进堆壳的净热（已减去蒸汽口取走的）。
    fn deadline(&self, heat: i64) -> Option<u64> {
        if self.manual_stop {
            return None;
        }
        let l = self.layout.lines();
        let distance = match self.mode {
            Mode::Full if heat > 0 => Some(l.high - self.shell_x24),
            Mode::Derated if heat > 0 => Some(l.stop - self.shell_x24),
            Mode::Derated if heat < 0 => Some(self.shell_x24 - l.low),
            Mode::Stopped if heat < 0 => Some(self.shell_x24 - l.start),
            _ => None,
        };
        let thermal = distance.map(|v| (v as u64).div_ceil(heat.unsigned_abs()));
        let burn = self.mode.factor();
        if burn == 0 {
            return thermal;
        }
        self.life
            .iter()
            .flatten()
            .copied()
            .filter(|&x| x != 0)
            .map(|x| x.div_ceil(burn))
            .chain(thermal)
            .min()
    }
    pub fn next_event_ms(&self) -> Option<u64> {
        self.next_event_with_steam_ms(0)
    }

    /// 蒸汽口每毫秒最多取 `max_per_ms_x24` 时，最早可能换状态的时刻：取热量在零和上限之间变，
    /// 所以取两头里较早的一个，只会早不会晚。
    pub fn next_event_with_steam_ms(&self, max_per_ms_x24: u64) -> Option<u64> {
        let heat = self.current_rates().shell_heat_x24;
        let cooled = heat.saturating_sub_unsigned(max_per_ms_x24);
        [heat, cooled]
            .into_iter()
            .filter_map(|h| self.deadline(h))
            .min()
    }

    pub fn advance(&mut self, dt_ms: u64) -> Step {
        self.advance_with_steam(dt_ms, SteamDraw::default())
    }

    /// 推进 `dt_ms`，同时让蒸汽口按 `draw` 从堆壳取热。
    pub fn advance_with_steam(&mut self, mut dt_ms: u64, mut draw: SteamDraw) -> Step {
        let mut out = Step {
            energy_mu: 0,
            mode: self.mode,
            events: Vec::new(),
            discarded_cooling_x24: 0,
            steam_heat_x24: 0,
        };
        while dt_ms != 0 {
            let r = self.current_rates();
            let take = draw.take(self.shell_x24, r.shell_heat_x24);
            let net = r.shell_heat_x24.saturating_sub_unsigned(take.per_ms);
            let dt = self
                .deadline(net)
                .unwrap_or(dt_ms)
                .min(take.ms.unwrap_or(dt_ms))
                .min(dt_ms);
            let steam = take.per_ms * dt;
            draw.budget_x24 -= steam;
            out.steam_heat_x24 += steam;
            let heat = i128::from(self.shell_x24) + i128::from(net) * i128::from(dt);
            if heat < 0 {
                out.discarded_cooling_x24 += heat.unsigned_abs()
            }
            self.shell_x24 = heat.max(0) as i64;
            // Active intervals cannot outlast a single loaded rod.
            let half = r.power_x2 * dt + u64::from(self.half_mu);
            out.energy_mu += half / 2;
            self.half_mu = half % 2 != 0;
            self.burn(dt, &mut out.events);
            self.transition(&mut out.events);
            dt_ms -= dt;
        }
        out.mode = self.mode;
        out
    }

    fn burn(&mut self, dt: u64, events: &mut Vec<Event>) {
        let used = self.mode.factor().saturating_mul(dt);
        if used == 0 {
            return;
        }
        for (r, row) in self.life.iter_mut().enumerate() {
            for (c, life) in row.iter_mut().enumerate() {
                if *life == 0 {
                    continue;
                }
                *life = life.saturating_sub(used);
                if *life == 0 {
                    events.push(Event::RodSpent {
                        row: r as u8,
                        col: c as u8,
                    })
                }
            }
        }
    }

    fn transition(&mut self, events: &mut Vec<Event>) {
        if self.manual_stop {
            return;
        }
        self.absorb_coolant();
        let heat = self.shell_x24;
        let l = self.layout.lines();
        match self.mode {
            Mode::Full if heat >= l.high => {
                self.mode = Mode::Derated;
                events.push(Event::Derated)
            }
            Mode::Derated if heat >= l.stop => {
                self.mode = Mode::Stopped;
                events.push(Event::Stopped);
                if !self.layout.cells.iter().flatten().any(|&c| c == Cell::Sink) {
                    events.push(Event::NoCooling)
                }
            }
            Mode::Derated if heat <= l.low => {
                self.mode = Mode::Full;
                events.push(Event::Recovered)
            }
            Mode::Stopped if heat <= l.start => {
                self.mode = Mode::Full;
                events.push(Event::Restarted)
            }
            _ => {}
        }
    }
}

fn bit(row: usize, col: usize) -> u32 {
    1 << (row * COLS + col)
}
