//! The replay driver owns all future inputs. Only the current power setting
//! crosses into the industrial model at a command boundary.
use mw_core::{Order, PowerCommand, Recipe, Snapshot};
use mw_industry::Line;
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
// Keep the command deadline and the two line clocks in one 32-byte prefix.
#[repr(C, align(32))]
pub struct Replay {
    // Cached queue front stays outside the industrial model. Equality with
    // the target always goes through the normal command path.
    next_command_ms: u64,
    line: Line,
    pending: VecDeque<PowerCommand>,
}

impl Replay {
    pub fn new(
        order: Order,
        recipe: Recipe,
        mut commands: Vec<PowerCommand>,
    ) -> Result<Self, &'static str> {
        let mut ids = HashSet::new();
        if commands.iter().any(|c| c.seq == 0 || !ids.insert(c.seq)) {
            return Err("seq must be positive and unique within a case");
        }
        commands.sort_unstable_by_key(|c| (c.at_ms, c.seq));

        // M0 commands only assign power. No production or observation is
        // allowed between them, so the last assignment in each group wins.
        let mut pending: VecDeque<_> = commands
            .chunk_by(|a, b| a.at_ms == b.at_ms)
            .map(|group| *group.last().unwrap())
            .collect();
        let initial = if pending.front().is_some_and(|cmd| cmd.at_ms == 0) {
            pending.pop_front().unwrap().powered
        } else {
            true
        };
        let line = Line::new(order, recipe, initial)?;
        if pending
            .back()
            .is_some_and(|cmd| cmd.at_ms > line.command_time_limit_ms())
        {
            return Err("simulation time exceeds the u64 millisecond range");
        }
        let next_command_ms = pending.front().map_or(u64::MAX, |cmd| cmd.at_ms);
        Ok(Self {
            line,
            pending,
            next_command_ms,
        })
    }

    pub fn now_ms(&self) -> u64 {
        self.line.now_ms()
    }

    pub fn completed_at_ms(&self) -> Option<u64> {
        self.line.completed_at_ms()
    }

    pub fn snapshot(&self) -> Snapshot {
        self.line.snapshot()
    }

    pub fn next_event_ms(&self) -> Option<u64> {
        self.line
            .next_internal_event_ms()
            .into_iter()
            .chain(self.pending.front().map(|cmd| cmd.at_ms))
            .min()
    }

    pub fn advance_to(&mut self, target_ms: u64) -> Result<(), &'static str> {
        if target_ms < self.next_command_ms {
            return self.line.advance_to(target_ms, None);
        }
        self.apply_commands(target_ms)
    }

    fn apply_commands(&mut self, target_ms: u64) -> Result<(), &'static str> {
        while let Some(cmd) = self.pending.front().filter(|cmd| cmd.at_ms <= target_ms) {
            self.line.advance_to(cmd.at_ms, Some(cmd.powered))?;
            self.pending.pop_front();
            self.next_command_ms = self.pending.front().map_or(u64::MAX, |cmd| cmd.at_ms);
        }
        self.line.advance_to(target_ms, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_core::Delivery;

    const ORDER: Order = Order {
        units: 56,
        batch_units: 7,
    };

    fn switch(at_ms: u64, seq: u64, powered: bool) -> PowerCommand {
        PowerCommand {
            at_ms,
            seq,
            powered,
        }
    }

    #[test]
    fn commands_are_never_delayed_by_a_cached_machine_deadline() {
        let recipe = Recipe {
            press_batch_ms: 10,
            transport_ms: 4,
            assembly_batch_ms: 8,
        };
        let mut driver = Replay::new(
            ORDER,
            recipe,
            vec![
                switch(8, 1, false),
                switch(11, 2, true),
                switch(13, 3, true),
                switch(13, 4, false),
                switch(17, 5, true),
            ],
        )
        .unwrap();
        driver.advance_to(7).unwrap();
        assert_eq!(driver.next_event_ms(), Some(8));
        driver.advance_to(8).unwrap();
        assert_eq!(driver.snapshot().press_progress_ms, 8);
        assert_eq!(driver.next_event_ms(), Some(11));
        driver.advance_to(16).unwrap();
        let s = driver.snapshot();
        assert_eq!((s.pressed, s.pressing, s.press_powered), (7, 0, false));
        let before = driver.clone();
        assert!(driver.advance_to(15).is_err());
        assert_eq!(driver, before);
        driver.advance_to(18).unwrap();
        let s = driver.snapshot();
        assert_eq!((s.assembling, s.press_progress_ms), (7, 1));
        driver.advance_to(u64::MAX).unwrap();
        assert_eq!(driver.snapshot().delivered, ORDER.units);
    }

    #[test]
    fn same_time_assignments_are_atomic_from_the_first_batch() {
        let recipe = Recipe {
            press_batch_ms: 10,
            transport_ms: 15,
            assembly_batch_ms: 12,
        };
        let mut replay = Replay::new(
            ORDER,
            recipe,
            vec![
                switch(0, 2, false),
                switch(0, 1, true),
                switch(1, 3, true),
                switch(11, 5, false),
                switch(11, 4, true),
            ],
        )
        .unwrap();
        assert_eq!(replay.snapshot().pressing, 0);
        assert_eq!(replay.line.next_internal_event_ms(), None);
        assert_eq!(replay.next_event_ms(), Some(1));
        replay.advance_to(11).unwrap();
        assert_eq!(replay.snapshot().pressed, 7);
        assert_eq!(replay.snapshot().pressing, 0);
        assert_eq!(replay.snapshot().in_transit, 7);
    }

    #[test]
    fn estimate_matches_finishing_without_future_commands_for_either_bottleneck() {
        let cmds = [
            switch(7, 1, false),
            switch(19, 2, true),
            switch(36, 3, false),
            switch(37, 4, true),
            switch(71, 5, false),
            switch(96, 6, true),
        ];
        // For each observation, rebuild a line that knows only the prefix of the
        // command stream, then actually drain it. Do not use ETA in this reference.
        for p in [1, 5, 13, 27] {
            for a in [1, 5, 13, 27] {
                let recipe = Recipe {
                    press_batch_ms: p,
                    transport_ms: 7,
                    assembly_batch_ms: a,
                };
                let mut all = Replay::new(ORDER, recipe, cmds.to_vec()).unwrap();
                for t in 0..=275 {
                    all.advance_to(t).unwrap();
                    let prefix = cmds.iter().copied().filter(|cmd| cmd.at_ms <= t).collect();
                    let mut known = Replay::new(ORDER, recipe, prefix).unwrap();
                    known.advance_to(t).unwrap();
                    assert_eq!(all.line, known.line);
                    while let Some(next) = known.next_event_ms() {
                        known.advance_to(next).unwrap();
                    }
                    let expected = known
                        .completed_at_ms()
                        .map_or(Delivery::PressPowerOff, Delivery::At);
                    assert_eq!(all.snapshot().delivery, expected, "p={p} a={a} t={t}");
                }
            }
        }
    }
}
