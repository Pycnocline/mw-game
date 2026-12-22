//! 网页监控的服务端一侧：探头清单、观看权限和画面采样。
//!
//! 权威线程每刻调用 [`Feed::publish_cameras`]；只有有人看着且到了节拍的探头才采样。
//! 权限：服务端还没有领地数据，也没记录探头由谁放置，所以只有管理员（服主）能看。
//! 领地数据接进来后按领地档放开。

use super::blocks::Loaded;
use super::Feed;
use mw_camera::{Actor, ActorKind};
use mw_console_gateway::{CameraInfo, CameraProvider};
use mw_factory_host::{camera_volume, FactoryState};
use mw_map_world::BlockSource;
use mw_world::{BlockPos, Chunk, ChunkPos};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

#[derive(Default)]
struct Listed {
    cameras: Vec<CameraInfo>,
    block_names: Vec<String>,
}

/// 网关线程读的探头清单。
pub(super) struct ServerCameras {
    listed: Mutex<Listed>,
    viewers: Mutex<Viewers>,
}

/// 判断账户能不能看监控。没设置前谁都不能看。
type Viewers = Box<dyn Fn(u64) -> bool + Send>;

impl Default for ServerCameras {
    fn default() -> Self {
        Self {
            listed: Mutex::default(),
            viewers: Mutex::new(Box::new(|_| false)),
        }
    }
}

impl ServerCameras {
    pub(super) fn set_viewers(&self, viewers: Viewers) {
        *self.viewers.lock().unwrap_or_else(|e| e.into_inner()) = viewers;
    }

    fn listed(&self) -> MutexGuard<'_, Listed> {
        self.listed.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn set_block_names(&self, names: Vec<String>) {
        self.listed().block_names = names;
    }
}

impl CameraProvider for ServerCameras {
    fn cameras(&self, account: u64) -> Vec<CameraInfo> {
        let allowed = (self.viewers.lock().unwrap_or_else(|e| e.into_inner()))(account);
        if !allowed {
            return Vec::new();
        }
        self.listed().cameras.clone()
    }

    fn block_names(&self) -> Vec<String> {
        self.listed().block_names.clone()
    }
}

fn id_of(pos: BlockPos) -> String {
    format!("{}_{}_{}", pos.x, pos.y, pos.z)
}

impl Feed {
    /// 更新探头清单，并给有人看的探头出一帧。`players` 在画面里只是匿名轮廓。
    pub fn publish_cameras(
        &self,
        factory: &FactoryState,
        game_ms: u64,
        chunks: &BTreeMap<ChunkPos, Chunk>,
        players: &[[f32; 3]],
    ) {
        let cameras = factory.cameras();
        let listed: Vec<CameraInfo> = cameras
            .iter()
            .map(|(pos, v)| CameraInfo {
                id: id_of(*pos),
                name: v.name.clone(),
                pos: [pos.x, pos.y, pos.z],
                powered: v.powered,
            })
            .collect();
        self.shared.cameras().listed().cameras = listed;
        let hub = self.shared.camera_hub();
        let terrain = Loaded {
            chunks,
            registry: &self.registry,
        };
        for id in hub.watched() {
            let Some((pos, view)) = cameras.iter().find(|(p, _)| id_of(*p) == id) else {
                // 探头拆掉了。
                hub.dark(&id, game_ms);
                continue;
            };
            if !view.powered {
                hub.dark(&id, view.last_on_ms);
                continue;
            }
            if !hub.due(&id, game_ms) {
                continue;
            }
            let volume = camera_volume(*pos, view);
            let mut scene = factory.camera_scene(&volume);
            scene.actors = players
                .iter()
                .map(|feet| Actor {
                    pos: feet.map(|v| (v * 32.0).floor() as i32),
                    kind: ActorKind::Player,
                })
                .collect();
            let block = |[x, y, z]: [i32; 3]| {
                terrain
                    .block(BlockPos::new(x, y, z))
                    .and_then(|b| u16::try_from(b.0).ok())
                    .unwrap_or(0)
            };
            hub.update(&id, game_ms, volume, block, |_| true, scene);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_admins_see_cameras() {
        let provider = ServerCameras::default();
        provider.listed().cameras = vec![CameraInfo {
            id: id_of(BlockPos::new(1, 64, 1)),
            name: String::new(),
            pos: [1, 64, 1],
            powered: true,
        }];
        assert!(provider.cameras(3).is_empty());
        provider.set_viewers(Box::new(|account| account == 3));
        assert_eq!(provider.cameras(3).len(), 1);
        assert!(provider.cameras(4).is_empty());
    }
}
