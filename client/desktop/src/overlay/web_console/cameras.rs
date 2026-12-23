//! 单机网页监控：每次地图节拍更新探头清单，给有人看的探头出一帧。

use mw_console_gateway::{CameraBoard, CameraHub, CameraInfo, CameraSample};
use mw_play::{camera_volume, CameraActor, CameraActorKind, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};
use std::sync::Arc;

/// 游戏线程一侧的探头清单和帧流。单机只有一个账户，自己的探头都能看。
pub(super) struct Cameras {
    pub(super) board: Arc<CameraBoard>,
    pub(super) hub: Arc<CameraHub>,
}

impl Cameras {
    pub(super) fn new(account: u64) -> Self {
        let board = Arc::new(CameraBoard::default());
        board.set_allowed(move |a| a == account);
        let hub = Arc::new(CameraHub::new(board.clone()));
        Self { board, hub }
    }

    /// 方块名按编号排好交给网页查贴图；一局里只需做一次。
    pub(super) fn name_blocks(&self, game: &VoxelGame) {
        let registry = game.registry();
        let names = (0..registry.len())
            .map(|i| {
                registry
                    .def(mw_world::BlockId(i as u32))
                    .map_or_else(String::new, |d| d.name.clone())
            })
            .collect();
        self.board.set_block_names(names);
    }

    pub(super) fn publish(&self, game: &VoxelGame) {
        // 探头只在主维度有画面；人在别的维度时保持原样，不当成探头被拆。
        if !game.active_dimension().is_main() {
            return;
        }
        let cameras: Vec<CameraSample> = game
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
        let block = |[x, y, z]: [i32; 3]| {
            game.block(BlockPos::new(x, y, z))
                .and_then(|b| u16::try_from(b.0).ok())
                .unwrap_or(0)
        };
        self.board
            .publish(&self.hub, game.clock_ms(), &cameras, block, |volume| {
                let mut scene = game.camera_scene(volume);
                scene.actors = actors(game);
                scene
            });
    }
}

/// 自己是匿名轮廓，生物按种类上色。
fn actors(game: &VoxelGame) -> Vec<CameraActor> {
    let at = |feet: [f32; 3], kind| CameraActor {
        pos: feet.map(|v| (v * 32.0).floor() as i32),
        kind,
    };
    let feet = game.player().body.pos;
    std::iter::once(at(feet.as_vec3().to_array(), CameraActorKind::Player))
        .chain(
            game.actor_instances(1.0)
                .into_iter()
                .map(|a| at(a.pos, CameraActorKind::Creature(0))),
        )
        .collect()
}
