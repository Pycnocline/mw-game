//! The pump at the root of a branching run: an extractor pipe with a hand crank, a clockwork
//! box or a small motor next to it. Same rules as [`crate::client::ItemLink`]: a pulse pulls one
//! packet from the source into the root line, a pulse that cannot happen is not saved up.

use super::fork::Ref;
use super::TreeLink;
use crate::grid::{Granted, MotorPort};
use crate::pump::{Drive, Pump, MAX_TURNS};
use crate::store::ItemStore;
use crate::{ItemId, Stack};
use mw_power::{LoadReq, Power as Watts};

/// The source seen by a pump whose root line carries a limiter: only items whose count in the
/// line is under the cap come out, and a packet cut to fit puts the rest back.
struct Capped<S> {
    inner: S,
    cap: u32,
    cargo: Vec<(ItemId, u32)>,
}

fn room(cap: u32, cargo: &[(ItemId, u32)], item: ItemId) -> u32 {
    cap.saturating_sub(cargo.iter().find(|(i, _)| *i == item).map_or(0, |e| e.1))
}

impl<S: ItemStore> ItemStore for Capped<S> {
    fn give(&mut self, stack: Stack) -> u32 {
        self.inner.give(stack)
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let (cap, cargo) = (self.cap, &self.cargo);
        let got = self
            .inner
            .take(max, &|i| filter(i) && room(cap, cargo, i) > 0)?;
        let keep = got.count.min(room(cap, cargo, got.item));
        if keep < got.count {
            self.inner.give(Stack {
                item: got.item,
                count: got.count - keep,
            });
        }
        (keep > 0).then_some(Stack { count: keep, ..got })
    }
}

impl TreeLink {
    /// Index of the segment that starts at the source.
    pub(super) fn root(&self) -> usize {
        self.segs
            .iter()
            .position(|s| s.from == crate::net_tree::Start::Root)
            .unwrap_or(0)
    }

    /// Puts a pump (or none) at the root entry. The pump's whitelist follows the root filter.
    pub fn set_pump(&mut self, mut pump: Option<Pump>, motor: Option<MotorPort>) {
        if let Some(p) = &mut pump {
            p.whitelist = self.lines[self.root()].whitelist.clone();
        }
        self.rouse();
        self.pump = pump;
        self.motor = motor;
    }

    /// The root pump, for saving its state and for matching the drive part next to it.
    pub fn pump(&self) -> Option<&Pump> {
        self.pump.as_ref()
    }

    /// Mutable root pump, to put saved clockwork state back.
    pub fn pump_mut(&mut self) -> Option<&mut Pump> {
        self.pump.as_mut()
    }

    /// The motor's grid port, refreshed before each solve.
    pub fn motor_mut(&mut self) -> Option<&mut MotorPort> {
        self.motor.as_mut()
    }

    /// One pull by hand at `now_ms`. True when a packet entered the line.
    pub fn hand_pulse(&mut self, now_ms: u64) -> bool {
        self.advance_to(now_ms);
        self.rouse();
        let root = self.root();
        let Some(mut pump) = self.pump.take() else {
            return false;
        };
        let ok = pump.drive == Drive::Hand && {
            let mut src = self.capped_source(root);
            pump.pulse(&mut self.lines[root], &mut src, &mut Granted::from_units(0))
                .is_ok()
        };
        self.pump = Some(pump);
        ok
    }

    /// Winds a clockwork pump to full at `now_ms`. True when any turn was added.
    pub fn wind(&mut self, now_ms: u64) -> bool {
        self.advance_to(now_ms);
        self.pump
            .as_mut()
            .is_some_and(|p| p.wind(MAX_TURNS, now_ms) > 0)
    }

    /// The source as the pump sees it: cut by the root line's limiter, if it has one.
    fn capped_source(&self, root: usize) -> Capped<Ref> {
        let line = &self.lines[root];
        Capped {
            inner: Ref(self.source.clone()),
            cap: line.limit.unwrap_or(u32::MAX),
            cargo: if line.limit.is_some() {
                line.cargo_by_item()
            } else {
                Vec::new()
            },
        }
    }

    pub(super) fn pump_due(&self) -> Option<u64> {
        self.pump.as_ref().and_then(Pump::due_ms)
    }

    pub(super) fn pump_requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let motor = self.pump.as_ref().is_some_and(|p| p.drive == Drive::Motor);
        match (&self.motor, motor && self.pump_due() == Some(now_ms)) {
            (Some(port), true) => vec![port.load(0)],
            _ => Vec::new(),
        }
    }

    pub(super) fn pump_step(&mut self, now_ms: u64, granted: &[Watts]) {
        if self.pump_due() != Some(now_ms) {
            return;
        }
        self.rouse();
        let root = self.root();
        let mut power = Granted::from_units(granted.first().copied().unwrap_or(0));
        let Some(mut pump) = self.pump.take() else {
            return;
        };
        let mut src = self.capped_source(root);
        let _ = pump.pulse(&mut self.lines[root], &mut src, &mut power);
        pump.consume_due();
        self.pump = Some(pump);
    }
}
