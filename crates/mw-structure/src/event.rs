//! What the tracker reports.

use crate::check::{Formed, Report};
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
