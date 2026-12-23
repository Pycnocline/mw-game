//! 测试用：让玩家直接在线。

use super::*;

impl AuthorityState {
    /// 不经租约往返，直接让持 `[编号; 32]` 票据的玩家在线并站到 `feet`。
    pub(in crate::authority) fn stand_for_test(&mut self, id: PlayerId, feet: [f32; 3]) {
        let ms = self.started.elapsed().as_millis() as u64;
        let pose = PlayerPose {
            feet,
            ..Default::default()
        };
        let entry = Entry {
            digest: hash_ticket(&[id.0 as u8; 32]),
            generation: 1,
            lease: 1,
            last_ms: ms,
            last_input: PlayerMove::default(),
            pose,
            published: true,
            budget: Budget::new(ms),
            told: Default::default(),
            walk: Default::default(),
            rel_vel: [0.0; 3],
            last_time_ms: self.world.now_ms(),
            version: 0,
            mode: mw_wire::MotionMode::Passive,
        };
        self.presence.0.insert(id, entry);
    }
}
