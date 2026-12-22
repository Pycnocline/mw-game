//! What the tracker reports.

use crate::check::{Check, Formed, Report};
use crate::tracker::Structures;
use mw_world::BlockPos;

/// A change in a tracked structure. `controller` is the controller's position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StructureEvent {
    /// Newly complete.
    Formed {
        controller: BlockPos,
        formed: Formed,
    },
    /// Still complete but different: segments or ports changed.
    Changed {
        controller: BlockPos,
        formed: Formed,
    },
    /// Not complete. Sent when a structure breaks and again whenever the list of
    /// problems changes, so a screen can follow it.
    Broken {
        controller: BlockPos,
        report: Report,
    },
    /// The controller block is gone; the structure is no longer tracked.
    Removed { controller: BlockPos },
}

impl Structures {
    /// Store a result that differs from the last one and report it.
    pub(crate) fn settle(&mut self, pos: BlockPos, now: Check, out: &mut Vec<StructureEvent>) {
        let Some(t) = self.tracked.get_mut(&pos) else {
            return;
        };
        let was = std::mem::replace(&mut t.last, now.clone());
        self.formed -= usize::from(matches!(was, Check::Formed(_)));
        self.formed += usize::from(matches!(now, Check::Formed(_)));
        let event = match (now, was) {
            (Check::Formed(formed), Check::Formed(_)) => StructureEvent::Changed {
                controller: pos,
                formed,
            },
            (Check::Formed(formed), _) => StructureEvent::Formed {
                controller: pos,
                formed,
            },
            (Check::Broken(report), _) => StructureEvent::Broken {
                controller: pos,
                report,
            },
        };
        self.send(event, out);
    }
}
