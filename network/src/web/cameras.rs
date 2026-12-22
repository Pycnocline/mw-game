//! 网页监控的服务端一侧：探头清单和画面采样。
//!
//! 权威线程每刻调用 [`Feed::publish_cameras`]；只有有人看着且到了节拍的探头才采样。
//! 权限：服务端还没有领地数据，也没记录探头由谁放置，所以只有管理员（服主）能看。
//! 领地数据接进来后按领地档放开。

use super::blocks::Loaded;
use super::Feed;
use mw_camera::{Actor, ActorKind};
use mw_console_gateway::{CameraInfo, CameraSample};
use mw_factory_host::{camera_volume, FactoryState};
use mw_map_world::BlockSource;
use mw_world::{BlockPos, Chunk, ChunkPos};
use std::collections::BTreeMap;

impl Feed {
    /// 更新探头清单，并给有人看的探头出一帧。`actors` 是玩家与生物，玩家只是匿名轮廓。
    pub fn publish_cameras(
        &self,
        factory: &FactoryState,
        game_ms: u64,
        chunks: &BTreeMap<ChunkPos, Chunk>,
        actors: &[Actor],
    ) {
        let cameras: Vec<CameraSample> = factory
            .cameras()
            .into_iter()
            .map(|(pos, view)| CameraSample {
                volume: camera_volume(pos, &view),
                last_on_ms: view.last_on_ms,
                info: CameraInfo {
                    id: format!("{}_{}_{}", pos.x, pos.y, pos.z),
                    name: view.name,
                    pos: [pos.x, pos.y, pos.z],
                    powered: view.powered,
                },
            })
            .collect();
        let terrain = Loaded {
            chunks,
            registry: &self.registry,
        };
        let block = |[x, y, z]: [i32; 3]| {
            terrain
                .block(BlockPos::new(x, y, z))
                .and_then(|b| u16::try_from(b.0).ok())
                .unwrap_or(0)
        };
        self.shared.cameras().publish(
            self.shared.camera_hub(),
            game_ms,
            &cameras,
            block,
            |volume| {
                let mut scene = factory.camera_scene(volume);
                scene.actors = actors.to_vec();
                scene
            },
        );
    }
}

/// 画面里的一个实体，`feet` 是脚下的世界坐标（米）。
pub(crate) fn actor(feet: [f32; 3], kind: ActorKind) -> Actor {
    Actor {
        pos: feet.map(|v| (v * 32.0).floor() as i32),
        kind,
    }
}
