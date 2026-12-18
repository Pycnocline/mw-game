//! A chain shares stock slots. Each link has exactly one producer and at
//! most one consumer. No power, world or production model is imported.
use mw_settle::{Note, NoteKind, Settleable, SteadyRun};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Machine {
    pub input: usize,
    pub output: usize,
    pub need: u64,
    pub period: u64,
    pub end: Option<u64>,
    pub blocked: Option<NoteKind>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct State {
    pub now: u64,
    pub slots: Vec<(u64, u64)>,
    pub machines: Vec<Machine>,
    pub energy_milli: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Toy {
    pub state: State,
    pub accelerated: bool,
    notes: Vec<Note>,
}

impl Toy {
    pub fn chain() -> Self {
        let mut t = Self::default();
        t.link(Some(10), 1, 2000, 10);
        t.link(None, 2, 3000, 10);
        t.start();
        t
    }

    pub fn independent(input: u64, cap: u64, accelerated: bool) -> Self {
        let mut t = Self {
            accelerated,
            ..Self::default()
        };
        t.link(Some(input), 2, 4000, cap);
        t.start();
        t
    }

    /// Some(stock) starts a new chain, None links to the previous output.
    pub fn link(&mut self, stock: Option<u64>, need: u64, period: u64, cap: u64) {
        let s = &mut self.state;
        if let Some(n) = stock {
            s.slots.push((n, n));
        }
        let output = s.slots.len();
        s.slots.push((0, cap));
        s.machines.push(Machine {
            input: output - 1,
            output,
            need,
            period,
            end: None,
            blocked: None,
        });
    }

    /// Start downstream first so slots freed at this timestamp are visible
    /// to producers. Output capacity is reserved at the start.
    pub fn start(&mut self) {
        let s = &mut self.state;
        for (i, m) in s.machines.iter_mut().enumerate().rev() {
            if m.end.is_some() {
                continue;
            }
            let (stored, cap) = s.slots[m.output];
            let wait = if stored >= cap {
                Some(NoteKind::StoreFull)
            } else if s.slots[m.input].0 < m.need {
                Some(NoteKind::Starved)
            } else {
                s.slots[m.input].0 -= m.need;
                m.end = Some(s.now + m.period);
                None
            };
            if let Some(kind) = wait.filter(|_| wait != m.blocked) {
                self.notes.push(Note {
                    kind,
                    subject: i as u32,
                    at_ms: s.now,
                    base: 1,
                    amount: stored,
                });
            }
            m.blocked = wait;
        }
    }
}

impl Settleable for Toy {
    fn next_event_ms(&self, _now: u64) -> Option<u64> {
        self.state.machines.iter().filter_map(|m| m.end).min()
    }

    fn advance_to(&mut self, to: u64) {
        let s = &mut self.state;
        if to == s.now {
            return;
        }
        let mut finished = false;
        for m in &mut s.machines {
            if let Some(end) = m.end {
                assert!(end >= to);
                s.energy_milli += (to - s.now) * 30;
                if end == to {
                    m.end = None;
                    s.slots[m.output].0 += 1;
                    finished = true;
                }
            }
        }
        s.now = to;
        if finished {
            self.start();
        }
    }

    fn drain_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    fn steady_run(&self, now: u64) -> Option<SteadyRun> {
        let [m] = self.state.machines.as_slice() else {
            return None;
        };
        if !self.accelerated || m.end != Some(now + m.period) {
            return None;
        }
        let (stored, cap) = self.state.slots[m.output];
        let available = 1 + self.state.slots[m.input].0 / m.need;
        Some(SteadyRun {
            period_ms: m.period,
            max_cycles: available.min(cap - stored),
        })
    }

    fn skip_steady(&mut self, run: SteadyRun, cycles: u64) {
        assert!((1..=run.max_cycles).contains(&cycles));
        let s = &mut self.state;
        let m = &mut s.machines[0];
        // The active cycle already holds its inputs. Complete the whole
        // span then run ordinary start logic exactly at its right edge.
        s.slots[m.input].0 -= (cycles - 1) * m.need;
        s.slots[m.output].0 += cycles;
        s.now += cycles * run.period_ms;
        s.energy_milli += cycles * run.period_ms * 30;
        m.end = None;
        self.start();
    }
}
