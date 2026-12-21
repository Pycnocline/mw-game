//! The pump at the root of a branching run: an extractor pipe with a hand crank, a clockwork
//! box or a small motor next to it. Same rules as [`crate::client::ItemLink`]: a pulse pulls one
//! packet from the source into the root line, a pulse that cannot happen is not saved up.

use super::fork::Ref;
use super::{Shared, TreeLink};
use crate::grid::{Granted, MotorPort};
use crate::pump::{Drive, Pump, MAX_TURNS};
use crate::store::ItemStore;
use mw_power::{LoadReq, Power as Watts};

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
        let root = self.root();
        let Some(mut pump) = self.pump.take() else {
            return false;
        };
        let ok = pump.drive == Drive::Hand && {
            let mut src = Ref(self.source.clone());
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
        let root = self.root();
        let mut power = Granted::from_units(granted.first().copied().unwrap_or(0));
        let Some(mut pump) = self.pump.take() else {
            return;
        };
        let src: Shared<dyn ItemStore> = self.source.clone();
        let _ = pump.pulse(&mut self.lines[root], &mut Ref(src), &mut power);
        pump.consume_due();
        self.pump = Some(pump);
    }
}
