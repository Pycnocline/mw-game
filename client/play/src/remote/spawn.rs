//! 联机出生和重连时等实际碰撞快照，期间仅推进视图流，不运行物理或编辑。

use crate::{FrameOutput, VoxelGame};
use glam::Vec3;
use mw_player::MiningEvent;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;

impl VoxelGame {
    pub(super) fn remote_collision(&self) -> BTreeSet<ChunkPos> {
        let body = self.player.body.aabb(&self.player.cfg);
        let lo = (body.min - glam::DVec3::Y).floor().as_ivec3();
        let hi = (body.max - glam::DVec3::splat(0.0001)).floor().as_ivec3();
        let mut chunks = BTreeSet::new();
        for x in [lo.x, hi.x] {
            for y in [lo.y, hi.y] {
                for z in [lo.z, hi.z] {
                    chunks.insert(BlockPos::new(x, y, z).chunk());
                }
            }
        }
        chunks
    }

    /// 连接中断后冻结，旧场景不能证明下次入场的碰撞就绪。
    pub fn suspend_remote(&mut self) {
        if let Some(edits) = &mut self.remote_edits {
            edits.collision = None;
        }
    }

    /// 安装服务端脚底位置，丢弃旧场景并等待脚下、身体和跨界邻块。
    pub fn apply_remote_spawn(&mut self, feet: [f32; 3]) {
        if self.remote_edits.is_none() {
            return;
        }
        self.reset_remote_life();
        for pos in self.loaded_chunks() {
            self.dim.streamer.revoke(pos);
        }
        let feet = Vec3::from_array(feet).as_dvec3();
        self.admin.spawn = feet;
        self.player.teleport(feet);
        let collision = self.remote_collision();
        if let Some(edits) = &mut self.remote_edits {
            edits.collision = Some(collision);
        }
    }

    /// 入场位置及全部实际碰撞区块均已安装。
    pub fn remote_ready(&self) -> bool {
        self.remote_edits
            .as_ref()
            .and_then(|e| e.collision.as_ref())
            .is_some_and(|waiting| waiting.is_empty())
    }

    pub(crate) fn frozen_remote_frame(&mut self) -> FrameOutput {
        let camera = self.player.camera();
        let update = if self
            .remote_edits
            .as_ref()
            .is_some_and(|e| e.collision.is_some())
        {
            let eye = camera.eye.floor().as_ivec3();
            self.dim.streamer.update(BlockPos::new(eye.x, eye.y, eye.z))
        } else {
            Default::default()
        };
        // 冻结时事件留给恢复后的第一帧处理，界面先看到同一批。
        let waiting = self.dim.streamer.world().pending_events().to_vec();
        self.feed.publish(waiting);
        FrameOutput {
            camera,
            meshes: update.meshes,
            removed: update.removed,
            target: None,
            mining: MiningEvent::Idle,
            holding: String::new(),
            drops: Vec::new(),
            opened: None,
            opened_vault: None,
            notices: Vec::new(),
            chest: None,
            furnace: None,
            #[cfg(feature = "factory")]
            sorter: None,
            #[cfg(feature = "factory")]
            cover: None,
            #[cfg(feature = "factory")]
            tank: None,
            #[cfg(feature = "factory")]
            label: None,
            vitals: self.vitals_view(),
            died: None,
            autosave_due: false,
            save_notices: Vec::new(),
            placed: None,
            space_mining: None,
            bench: false,
            environment: self.environment_view(),
            actors: Vec::new(),
            fx_events: Vec::new(),
        }
    }
}
