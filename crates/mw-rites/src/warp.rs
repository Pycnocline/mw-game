use crate::RiteState;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    lost: u32,
}
impl RiteState for Table {
    fn valid(&self) -> bool {
        true
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchRefuse {
    Halted,
    OutputProtected,
}
impl std::fmt::Display for BatchRefuse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Halted => "失稳停机，需要稳谐砖",
            Self::OutputProtected => "输出保护",
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarpNotice {
    None,
    Warn,
    Stop,
}

impl Table {
    pub fn counter(&self) -> u32 {
        self.lost
    }
    pub fn can_start(&self) -> bool {
        self.lost < 40
    }
    pub fn stabilize(&mut self) {
        self.lost = 0
    }
    pub fn wipe_cloth(&mut self) {}
    /// tank_room is free space before this batch. The host commits the tank fill on success.
    pub fn on_craft(
        &mut self,
        destroyed_free: u32,
        destroy_allowed: bool,
        tank_room: u32,
    ) -> Result<WarpNotice, BatchRefuse> {
        if !self.can_start() {
            return Err(BatchRefuse::Halted);
        }
        self.finish_started(destroyed_free, destroy_allowed, tank_room)
    }
    /// Already running batches finish even if another one has halted new starts.
    pub fn finish_started(
        &mut self,
        free: u32,
        destroy_allowed: bool,
        tank_room: u32,
    ) -> Result<WarpNotice, BatchRefuse> {
        let lost = free.saturating_sub(tank_room);
        if lost > 0 && !destroy_allowed {
            return Err(BatchRefuse::OutputProtected);
        }
        self.lost = self.lost.saturating_add(lost);
        Ok(match self.lost {
            0..=19 => WarpNotice::None,
            20..=39 => WarpNotice::Warn,
            _ => WarpNotice::Stop,
        })
    }
}
