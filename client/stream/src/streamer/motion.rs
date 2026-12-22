//! 快速移动时的加载优先级：生成和网格从玩家即将到达的地方排起。
//!
//! 只改先后，不改范围：要加载和保留的区块仍以玩家所在区块为中心。

use super::ChunkStreamer;
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 低于这个速度（方块每秒）照旧从脚下向外加载。
const MIN_SPEED: f32 = 30.0;
/// 往前看多少秒。
const LOOK_AHEAD: f32 = 0.75;

impl ChunkStreamer {
    /// 玩家当前速度，方块每秒。每帧在 [`Self::update`] 前设。
    pub fn set_motion(&mut self, velocity: [f32; 3]) {
        let limit = [self.cfg.radius_h / 2, self.cfg.radius_v / 2];
        self.lead = lead_chunks(velocity, limit[0], limit[1]);
    }

    /// 排队时当作中心的区块。
    pub(super) fn focus(&self) -> ChunkPos {
        let [x, y, z] = self.lead;
        ChunkPos::new(self.center.x + x, self.center.y + y, self.center.z + z)
    }
}

/// 速度换成优先点偏移（区块），水平与竖直分别不超过给定值。
fn lead_chunks(v: [f32; 3], max_h: i32, max_v: i32) -> [i32; 3] {
    let speed = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if speed < MIN_SPEED {
        return [0; 3];
    }
    let to =
        |c: f32, max: i32| ((c * LOOK_AHEAD / CHUNK_SIZE as f32).round() as i32).clamp(-max, max);
    [to(v[0], max_h), to(v[1], max_v), to(v[2], max_h)]
}

/// 按离优先点的距离重排加载偏移。
pub(super) fn sort_toward(offsets: &mut [[i32; 3]], lead: [i32; 3]) {
    offsets.sort_by_key(|o| {
        (0..3)
            .map(|i| i64::from(o[i] - lead[i]).pow(2))
            .sum::<i64>()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_keeps_the_player_first_and_flying_looks_ahead() {
        assert_eq!(lead_chunks([5.6, 0.0, 0.0], 6, 3), [0; 3]);
        assert_eq!(lead_chunks([100.0, 0.0, 0.0], 6, 3), [5, 0, 0]);
        assert_eq!(lead_chunks([0.0, -200.0, 0.0], 6, 3), [0, -3, 0]);
        let mut offsets = vec![[-2, 0, 0], [0, 0, 0], [4, 0, 0]];
        sort_toward(&mut offsets, [5, 0, 0]);
        assert_eq!(offsets, vec![[4, 0, 0], [0, 0, 0], [-2, 0, 0]]);
    }
}
