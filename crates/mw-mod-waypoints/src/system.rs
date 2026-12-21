//! 路标系统：把命令、快照与持久化接到运行时；规则在 [`WaypointsSnapshot`]。

use crate::state::WaypointsSnapshot;
use mw_runtime::{Context, System, Wake};

/// 路标域的命令、快照与持久化标识。
pub const WAYPOINTS_ID: &str = "base:waypoints";

#[derive(Default)]
pub(crate) struct Waypoints {
    pub(crate) state: WaypointsSnapshot,
}

impl System for Waypoints {
    type Snapshot = WaypointsSnapshot;
    fn name(&self) -> &'static str {
        WAYPOINTS_ID
    }
    fn writes(&self) -> &[&'static str] {
        &[WAYPOINTS_ID]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::Idle
    }

    fn command_as(&mut self, player: u64, _now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "命令编码无效")?;
        self.state.apply(player, text)
    }

    fn snapshot(&self) -> WaypointsSnapshot {
        self.state.clone()
    }

    fn save(&self) -> Vec<u8> {
        self.state.save()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("路标域版本无效".into());
        }
        Ok(Self {
            state: WaypointsSnapshot::open(Some(bytes))?,
        })
    }
}
