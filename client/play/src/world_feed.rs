//! 最近一帧的世界事件，供宿主界面（地图等）增量更新，不必每帧重扫世界。

use crate::game::VoxelGame;
use mw_world::{ChunkPos, WorldEvent, AIR};

/// 最近一帧取走的世界事件，附帧序号。
#[derive(Debug, Default)]
pub(crate) struct WorldFeed {
    frame: u64,
    events: Vec<WorldEvent>,
}

impl WorldFeed {
    /// 换成新一帧的事件。
    pub(crate) fn publish(&mut self, events: Vec<WorldEvent>) {
        self.frame += 1;
        self.events = events;
    }
}

impl VoxelGame {
    /// 最近一帧的序号与活动维度的世界事件。序号比上次读到的大 1 才能只按这批事件更新，
    /// 差得更多说明漏了帧，应当整体重读。换维度后坐标含义变了，也应整体重读。
    pub fn frame_events(&self) -> (u64, &[WorldEvent]) {
        (self.feed.frame, &self.feed.events)
    }

    /// 区块已载入且整块都是空气。
    pub fn chunk_is_air(&self, chunk: ChunkPos) -> bool {
        let world = self.dim.streamer.world();
        world.chunk(chunk).is_some_and(|c| c.uniform() == Some(AIR))
    }
}
