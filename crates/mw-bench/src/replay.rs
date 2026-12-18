use crate::{Checkpoint, CommandLog, LogEntry, LogError, Observation};
use std::collections::BTreeSet;
pub trait Replayable {
    fn apply(&mut self, e: &LogEntry) -> Result<(), String>;
    fn advance_to(&mut self, at_ms: u64) -> Result<(), String>;
    fn observe(&self) -> Observation;
    fn save(&self) -> Vec<u8>;
    fn load(&mut self, bytes: &[u8]) -> Result<(), String>;
}
#[derive(Clone, Copy, Debug, Default)]
pub enum Stepping {
    #[default]
    Direct,
    Every(u64),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct ReplayOpts {
    pub step: Stepping,
    pub save_load_at: Option<u64>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum ReplayError {
    InvalidStep,
    Log(LogError),
    Target { at_ms: u64, message: String },
    TimeMismatch { want: u64, got: u64 },
    RestoreChanged(u64),
}

pub fn replay(
    t: &mut dyn Replayable,
    log: &CommandLog,
    probes: &[u64],
    o: &ReplayOpts,
) -> Result<Vec<Checkpoint>, ReplayError> {
    if matches!(o.step, Stepping::Every(0)) {
        return Err(ReplayError::InvalidStep);
    }
    log.validate().map_err(ReplayError::Log)?;
    let probes: BTreeSet<u64> = probes.iter().copied().collect();
    let times: BTreeSet<_> = probes
        .iter()
        .copied()
        .chain(log.entries.iter().map(|e| e.at_ms))
        .chain(o.save_load_at)
        .collect();
    let mut cmds = log.entries.iter().peekable();
    let mut now = t.observe().at_ms;
    let mut out = Vec::new();
    for at in times {
        let err = |message| ReplayError::Target { at_ms: at, message };
        if at < now {
            return Err(ReplayError::TimeMismatch { want: at, got: now });
        }
        if let Stepping::Every(n) = o.step {
            // Preserve the step grid across off-grid commands and probes.
            while let Some(mid) = now.checked_add(n - now % n).filter(|&next| next < at) {
                t.advance_to(mid).map_err(|message| ReplayError::Target {
                    at_ms: mid,
                    message,
                })?;
                now = mid;
            }
        }
        t.advance_to(at).map_err(err)?;
        now = at;
        while let Some(e) = cmds.next_if(|e| e.at_ms == at) {
            t.apply(e).map_err(err)?
        }
        if o.save_load_at == Some(at) {
            let before = t.observe();
            let bytes = t.save();
            t.load(&bytes).map_err(err)?;
            if before != t.observe() {
                return Err(ReplayError::RestoreChanged(at));
            }
        }
        if probes.contains(&at) {
            let snapshot = t.observe();
            if snapshot.at_ms != at {
                return Err(ReplayError::TimeMismatch {
                    want: at,
                    got: snapshot.at_ms,
                });
            }
            out.push(snapshot.into());
        }
    }
    Ok(out)
}
