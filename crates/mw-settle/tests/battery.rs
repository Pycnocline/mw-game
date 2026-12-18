use mw_settle::{fast_forward, Note, NoteKind, Settleable};

struct BatteryToy {
    now: u64,
    held: u64,
    gear: u64,
    progress: u64,
    ingots: u64,
    notes: Vec<Note>,
}

impl Settleable for BatteryToy {
    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        (self.held >= 30).then(|| now_ms + (4000 - self.progress).min(self.held / 30))
    }

    fn advance_to(&mut self, to_ms: u64) {
        let dt = to_ms - self.now;
        self.now = to_ms;
        if self.held < 30 {
            return;
        }
        self.held -= 30 * dt;
        self.progress += dt;
        if self.progress == 4000 {
            self.gear += 1;
            self.ingots -= 2;
            self.progress = 0;
        }
        if self.held < 30 {
            self.notes.push(Note {
                at_ms: to_ms,
                base: 1,
                subject: 1,
                kind: NoteKind::PowerLost,
                amount: self.held,
            });
        }
    }

    fn drain_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }
}

#[test]
fn simulated_supply_stops_mid_cycle_before_spending_fractional_power() {
    let mut t = BatteryToy {
        now: 0,
        held: 1_000_000,
        gear: 0,
        progress: 0,
        ingots: 98,
        notes: vec![],
    };
    assert!(fast_forward(&mut t, 0, 600_000, 100).unwrap().done);
    assert_eq!((t.held, t.gear, t.progress, t.ingots), (10, 8, 1333, 82));
    let events = t.drain_notes();
    let [event] = events.as_slice() else { panic!() };
    assert_eq!((event.kind, event.at_ms), (NoteKind::PowerLost, 33_333));
}
