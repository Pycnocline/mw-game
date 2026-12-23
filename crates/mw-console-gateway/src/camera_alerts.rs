//! Which cameras were broken or lost power since the last tick, each with a
//! picture taken at that moment. Kept in memory only.

use crate::camera::{AlertKind, CameraAlert};
use crate::camera_board::CameraSample;
use mw_camera::{Publisher, Scene, Volume};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// How many alerts are remembered.
const KEPT: usize = 16;
/// A camera whose power flickers raises at most one power alert per this much
/// game time.
const QUIET_MS: u64 = 10_000;

#[derive(Default)]
pub(crate) struct Alerts {
    /// The cameras of the last tick, by id.
    seen: BTreeMap<String, Seen>,
    queue: VecDeque<CameraAlert>,
    seq: u64,
}

struct Seen {
    name: String,
    pos: [i32; 3],
    powered: bool,
    volume: Volume,
    /// Game time of the last power alert.
    alerted: Option<u64>,
}

impl Alerts {
    /// Compares `cameras` with the previous tick. `block` and `scene` are only
    /// read for cameras that raise an alert.
    pub fn observe(
        &mut self,
        game_ms: u64,
        cameras: &[CameraSample],
        block: &impl Fn([i32; 3]) -> u16,
        scene: &impl Fn(&Volume) -> Scene,
    ) {
        let mut before = std::mem::take(&mut self.seen);
        let mut raised = Vec::new();
        for c in cameras {
            let old = before.remove(&c.info.id);
            let mut alerted = old.as_ref().and_then(|o| o.alerted);
            let lost_power = old.is_some_and(|o| o.powered) && !c.info.powered;
            if lost_power && alerted.is_none_or(|t| game_ms.saturating_sub(t) >= QUIET_MS) {
                alerted = Some(game_ms);
                let what = (c.info.name.clone(), c.info.pos, c.volume);
                raised.push((AlertKind::PowerLost, c.info.id.clone(), what));
            }
            let seen = Seen {
                name: c.info.name.clone(),
                pos: c.info.pos,
                powered: c.info.powered,
                volume: c.volume,
                alerted,
            };
            self.seen.insert(c.info.id.clone(), seen);
        }
        for (id, o) in before {
            raised.push((AlertKind::Removed, id, (o.name, o.pos, o.volume)));
        }
        // Only the newest `KEPT` survive, so older ones need no picture.
        let skip = raised.len().saturating_sub(KEPT);
        for (kind, id, (name, pos, volume)) in raised.into_iter().skip(skip) {
            let frame =
                Publisher::default().update(game_ms, volume, block, |_| true, scene(&volume));
            self.seq += 1;
            self.queue.push_back(CameraAlert {
                seq: self.seq,
                kind,
                id,
                name,
                pos,
                game_ms,
                frame: Arc::new(frame.encode()),
            });
        }
        while self.queue.len() > KEPT {
            self.queue.pop_front();
        }
    }

    /// Alerts newer than `seq`, oldest first.
    pub fn after(&self, seq: u64) -> Vec<CameraAlert> {
        self.queue.iter().filter(|a| a.seq > seq).cloned().collect()
    }
}
