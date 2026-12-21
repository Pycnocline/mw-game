//! 一页里同时只有一份预演。

use crate::json;
use mw_rehearsal::{Rehearsal, Snapshot};

#[derive(Default)]
pub(crate) struct Session {
    pub(crate) input: Vec<u8>,
    pub(crate) output: Vec<u8>,
    sim: Option<Rehearsal>,
}

impl Session {
    fn done(&mut self, result: Result<String, String>) -> u32 {
        let (ok, text) = match result {
            Ok(text) => (1, text),
            Err(text) => (0, text),
        };
        self.output = text.into_bytes();
        ok
    }

    pub(crate) fn load(&mut self) -> u32 {
        self.sim = None;
        let result = Snapshot::decode(&self.input)
            .and_then(|snap| Rehearsal::load(&snap))
            .map(|sim| {
                self.sim = Some(sim);
                String::new()
            });
        self.done(result)
    }

    pub(crate) fn change(&mut self) -> u32 {
        let result = json::change(&self.input).and_then(|c| {
            let sim = self.sim.as_mut().ok_or("还没有装载快照")?;
            sim.apply(&c).map(|()| String::new())
        });
        self.done(result)
    }

    pub(crate) fn run(&mut self, ms: u64, step_ms: u64) -> u32 {
        let result = match self.sim.as_mut() {
            Some(sim) => sim.run(ms, step_ms).map(|()| String::new()),
            None => Err("还没有装载快照".into()),
        };
        self.done(result)
    }

    pub(crate) fn report(&mut self) -> u32 {
        let result = self
            .sim
            .as_ref()
            .map(|sim| json::report(&sim.report()))
            .ok_or_else(|| "还没有装载快照".to_owned());
        self.done(result)
    }
}
