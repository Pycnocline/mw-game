//! `/tntspeed`：连锁速度，只影响之后点着的。
use super::{AuthorityState, BlastHost, BlastState, Group};

impl BlastHost {
    pub(super) fn set_speed(&mut self, cells_per_second: u16) {
        self.speed = Some(cells_per_second);
        for g in self.groups.values_mut() {
            g.state.set_speed(cells_per_second);
        }
    }
}

impl AuthorityState {
    pub(in crate::authority) fn set_blast_speed(&mut self, cells_per_second: u16) {
        self.wildlife.blast.set_speed(cells_per_second);
    }
}

/// 新开的一组，按设过的速度起步。
pub(super) fn fresh(now_ms: u64, speed: Option<u16>) -> Group {
    let mut state = BlastState::at(now_ms);
    if let Some(n) = speed {
        state.set_speed(n);
    }
    Group {
        state,
        ..Group::default()
    }
}
