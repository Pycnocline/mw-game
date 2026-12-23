//! Time passing inside a line while no packet reaches the end of its segment.
use super::Line;

impl Line {
    // Neither end is touched when the entry cannot pull and every packet
    // stays in transit. A packet already waiting must retry even for dt = 0.
    pub(crate) fn advance_in_flight(&mut self, dt: u64, pumped: bool) -> bool {
        if (!pumped && self.entry_free()) || dt > u64::from(u32::MAX) {
            return false;
        }
        if !self.quiet_for(dt) {
            return false;
        }
        let ms = dt as u32;
        if ms > 0 {
            self.step(ms);
        }
        true
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    /// No packet waits for its next segment or gets there within `dt`.
    pub(crate) fn quiet_for(&self, dt: u64) -> bool {
        let mut slots = self.slots.iter().zip(&self.segs);
        slots.all(|(slot, seg)| {
            slot.is_none_or(|s| u64::from(seg.service_ms.saturating_sub(s.elapsed)) > dt)
        })
    }

    /// Lets `dt` ms pass in a line that is [`Self::quiet_for`] as long.
    pub(crate) fn coast(&mut self, dt: u64) {
        match u32::try_from(dt) {
            Ok(ms) => self.step(ms),
            // A packet cannot be quiet for that long, so there is none.
            Err(_) => self.now_ms += dt,
        }
    }
}
