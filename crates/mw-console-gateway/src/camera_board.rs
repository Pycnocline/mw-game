//! The host side every game host shares: the camera list, who may watch it,
//! which cameras disappeared, and feeding [`CameraHub`] once per tick.

use crate::camera::{CameraAlert, CameraHub, CameraInfo, CameraProvider, LostCamera};
use crate::camera_alerts::Alerts;
use mw_camera::{Scene, Volume};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

/// How many removed cameras are remembered.
const LOST_KEPT: usize = 16;

/// One camera as the host sees it this tick.
pub struct CameraSample {
    /// What the browser is told.
    pub info: CameraInfo,
    /// What it looks at.
    pub volume: Volume,
    /// Game time of the last picture while it had power.
    pub last_on_ms: u64,
}

/// Decides whether an account may see the cameras at all.
type Allowed = Box<dyn Fn(u64) -> bool + Send>;

#[derive(Default)]
struct Listed {
    cameras: Vec<CameraInfo>,
    lost: VecDeque<LostCamera>,
    block_names: Vec<String>,
    alerts: Alerts,
}

/// Camera list shared by the simulation thread and the gateway threads.
pub struct CameraBoard {
    listed: Mutex<Listed>,
    allowed: Mutex<Allowed>,
}

impl Default for CameraBoard {
    /// Nobody may watch until [`CameraBoard::set_allowed`] says so.
    fn default() -> Self {
        Self {
            listed: Mutex::default(),
            allowed: Mutex::new(Box::new(|_| false)),
        }
    }
}

impl CameraBoard {
    fn listed(&self) -> MutexGuard<'_, Listed> {
        self.listed.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn allows(&self, account: u64) -> bool {
        (self.allowed.lock().unwrap_or_else(|e| e.into_inner()))(account)
    }

    /// Sets who may watch.
    pub fn set_allowed(&self, allowed: impl Fn(u64) -> bool + Send + 'static) {
        *self.allowed.lock().unwrap_or_else(|e| e.into_inner()) = Box::new(allowed);
    }

    /// Block names, indexed by the ids the `block` closure of
    /// [`CameraBoard::publish`] returns.
    pub fn set_block_names(&self, names: Vec<String>) {
        self.listed().block_names = names;
    }

    /// Takes this tick's full camera list and publishes a frame for each
    /// watched camera that is due. A camera that was listed before and is not
    /// now counts as removed. A removal or a loss of power also raises an
    /// alert carrying a picture. `scene` is only called for watched cameras
    /// and for cameras that just raised an alert.
    pub fn publish(
        &self,
        hub: &CameraHub,
        game_ms: u64,
        cameras: &[CameraSample],
        block: impl Fn([i32; 3]) -> u16,
        scene: impl Fn(&Volume) -> Scene,
    ) {
        self.listed()
            .alerts
            .observe(game_ms, cameras, &block, &scene);
        self.relist(game_ms, cameras);
        for id in hub.watched() {
            let Some(c) = cameras.iter().find(|c| c.info.id == id) else {
                hub.dark(&id, game_ms);
                continue;
            };
            if !c.info.powered {
                hub.dark(&id, c.last_on_ms);
            } else if hub.due(&id, game_ms) {
                let scene = scene(&c.volume);
                hub.update(&id, game_ms, c.volume, &block, |_| true, scene);
            }
        }
    }

    fn relist(&self, game_ms: u64, cameras: &[CameraSample]) {
        let mut l = self.listed();
        let next: Vec<CameraInfo> = cameras.iter().map(|c| c.info.clone()).collect();
        let gone: Vec<LostCamera> = l
            .cameras
            .iter()
            .filter(|old| !next.iter().any(|c| c.id == old.id))
            .map(|old| LostCamera {
                id: old.id.clone(),
                name: old.name.clone(),
                pos: old.pos,
                game_ms,
            })
            .collect();
        l.lost.retain(|x| !next.iter().any(|c| c.id == x.id));
        for x in gone {
            l.lost.push_front(x);
        }
        l.lost.truncate(LOST_KEPT);
        l.cameras = next;
    }

    /// Map markers (`{x, z, name, id}`) of the cameras `account` may see.
    pub fn markers(&self, account: u64) -> Vec<Value> {
        self.cameras(account)
            .into_iter()
            .map(|c| json!({"x": c.pos[0], "z": c.pos[2], "name": c.name, "id": c.id}))
            .collect()
    }
}

impl CameraProvider for CameraBoard {
    fn cameras(&self, account: u64) -> Vec<CameraInfo> {
        if !self.allows(account) {
            return Vec::new();
        }
        self.listed().cameras.clone()
    }

    fn lost(&self, account: u64) -> Vec<LostCamera> {
        if !self.allows(account) {
            return Vec::new();
        }
        self.listed().lost.iter().cloned().collect()
    }

    fn alerts(&self, account: u64, after: u64) -> Vec<CameraAlert> {
        if !self.allows(account) {
            return Vec::new();
        }
        self.listed().alerts.after(after)
    }

    fn block_names(&self) -> Vec<String> {
        self.listed().block_names.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_camera::Facing;

    fn sample(x: i32) -> CameraSample {
        CameraSample {
            info: CameraInfo {
                id: x.to_string(),
                name: String::new(),
                pos: [x, 64, 0],
                powered: true,
            },
            volume: Volume::new([x, 64, 0], Facing::North, 8),
            last_on_ms: 0,
        }
    }

    #[test]
    fn lists_only_for_allowed_accounts_and_remembers_removed_cameras() {
        let board = std::sync::Arc::new(CameraBoard::default());
        let hub = CameraHub::new(board.clone());
        let publish = |t, list: &[CameraSample]| {
            board.publish(&hub, t, list, |_| 0, |_| Scene::default());
        };
        publish(1, &[sample(1), sample(2)]);
        assert!(board.cameras(3).is_empty() && board.markers(3).is_empty());
        board.set_allowed(|a| a == 3);
        assert_eq!(board.cameras(3).len(), 2);
        publish(2, &[sample(2)]);
        assert_eq!(board.lost(3)[0].pos, [1, 64, 0]);
        assert_eq!(board.lost(3)[0].game_ms, 2);
        assert!(board.lost(4).is_empty());
        publish(3, &[sample(1), sample(2)]);
        assert!(board.lost(3).is_empty());
    }
}
