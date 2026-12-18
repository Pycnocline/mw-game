//! Advance the line to each event and transfer ownership between stages.
use super::{
    State, Work, ASSEMBLY, BATCH, CAPACITY, CLOCK_LIMIT, GEAR, OUTPUT, PIPE, PRESS, QUEUE_BATCHES,
    WAREHOUSE,
};

impl State {
    pub(super) fn advance(&mut self, delta_ms: u32, start_at_end: bool) -> Result<(), String> {
        let end = self.now_ms + u64::from(delta_ms);
        if end > CLOCK_LIMIT {
            return Err("游戏时钟已达上限".into());
        }
        while self.now_ms < end {
            let remaining = end - self.now_ms;
            let dt = self.next_delta().map_or(remaining, |d| d.min(remaining));
            self.step(dt, dt < remaining || start_at_end);
        }
        Ok(())
    }

    /// Run the same event loop on a copy until further work needs external input.
    pub(super) fn forecast(&self) -> Self {
        let mut forecast = self.clone();
        while let Some(dt) = forecast.next_delta() {
            forecast.step(dt, true);
        }
        forecast
    }

    fn next_delta(&self) -> Option<u64> {
        let remaining = |job: Option<Work>, duration, mask| {
            job.filter(|w| self.connected(mask) && w.progress < duration)
                .map(|w| duration - w.progress)
        };
        [
            remaining(self.press, GEAR.press_batch_ms, PRESS),
            remaining(self.transit.front().copied(), GEAR.transport_ms, PIPE),
            remaining(self.assembly, GEAR.assembly_batch_ms, ASSEMBLY),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn step(&mut self, dt: u64, start: bool) {
        self.now_ms += dt;
        if self.connected(PRESS) {
            if let Some(w) = &mut self.press {
                w.progress = (w.progress + dt).min(GEAR.press_batch_ms);
            }
        }
        if self.connected(PIPE) {
            for w in &mut self.transit {
                w.progress += dt;
            }
        }
        if self.connected(ASSEMBLY) {
            if let Some(w) = &mut self.assembly {
                w.progress = (w.progress + dt).min(GEAR.assembly_batch_ms);
            }
        }
        self.settle(BATCH, start);
    }

    // Move each owned batch downstream at most once. A full or disconnected
    // destination leaves the completed batch at its current machine.
    pub(super) fn settle(&mut self, batch: u32, start: bool) {
        if self
            .assembly
            .is_some_and(|w| w.progress == GEAR.assembly_batch_ms)
            && self.connected(WAREHOUSE | OUTPUT)
            && CAPACITY - self.stock >= batch
        {
            let w = self.assembly.take().unwrap();
            let ticket = &mut self.orders[w.ticket];
            self.stock += batch;
            if ticket.cancelled {
                ticket.surplus += batch;
            } else {
                ticket.delivered += batch;
                if ticket.delivered == ticket.units {
                    ticket.completed_at = Some(self.now_ms);
                }
            }
        }
        while self
            .transit
            .front()
            .is_some_and(|w| w.progress == GEAR.transport_ms)
        {
            self.waiting
                .push_back(self.transit.pop_front().unwrap().ticket);
        }
        if start && self.assembly.is_none() && self.connected(ASSEMBLY) {
            self.assembly = self.waiting.pop_front().map(|ticket| Work {
                ticket,
                progress: 0,
            });
        }
        if self
            .press
            .is_some_and(|w| w.progress == GEAR.press_batch_ms)
            && self.connected(PIPE)
            && self.waiting.len() + self.transit.len() < QUEUE_BATCHES
        {
            let w = self.press.take().unwrap();
            self.transit.push_back(Work {
                ticket: w.ticket,
                progress: 0,
            });
        }
        if start && self.press.is_none() && self.connected(PRESS | WAREHOUSE) {
            if let Some(ticket) = self.orders.iter().position(|o| o.reserved > 0) {
                let order = &mut self.orders[ticket];
                order.reserved -= batch;
                order.started += batch;
                self.raw -= batch;
                self.press = Some(Work {
                    ticket,
                    progress: 0,
                });
            }
        }
    }
}
