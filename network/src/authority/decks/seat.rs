//! 载具的座位在哪、谁坐着，以及停车会占到哪些区块。
use super::Decks;
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::collections::BTreeSet;

impl Decks {
    /// 核心上面坐着的人脚在主世界哪里。
    pub(in crate::authority) fn seat(&self, key: SpaceKey) -> Option<[f64; 3]> {
        let fleet = &self.yard.as_ref()?.fleet;
        let core = fleet.core(key)?;
        let mid = [
            f64::from(core.x) + 0.5,
            f64::from(core.y) + 1.0,
            f64::from(core.z) + 0.5,
        ];
        Some(fleet.pose(key)?.point_out(mid))
    }

    /// 这个玩家是不是正坐在这辆的驾驶位上，`feet` 是他报的格子坐标。
    pub(in crate::authority) fn seated(&self, player: PlayerId, key: u32, feet: [f32; 3]) -> bool {
        let Some(yard) = self.yard.as_ref() else {
            return false;
        };
        yard.driven_by(player) == Some(SpaceKey(key)) && self.beside_seat(key, feet, 0.1)
    }

    /// 离这辆的座位各方向都不到 `within` 格。
    pub(in crate::authority) fn beside_seat(&self, key: u32, feet: [f32; 3], within: f32) -> bool {
        let yard = self.yard.as_ref();
        let core = yard.and_then(|y| y.fleet.core(SpaceKey(key)));
        core.is_some_and(|c| {
            let seat = [c.x as f32 + 0.5, c.y as f32 + 1.0, c.z as f32 + 0.5];
            (0..3).all(|i| (seat[i] - feet[i]).abs() < within)
        })
    }

    /// 停车可能碰到的全部区块。
    pub(in crate::authority) fn landing(&self, key: SpaceKey) -> BTreeSet<ChunkPos> {
        /// 停车会往四周和上面挪几格找空位，再加摆正时的零头。
        const ROOM: i32 = 6;
        let around = || {
            let fleet = &self.yard.as_ref()?.fleet;
            let (pose, (lo, hi)) = (fleet.pose(key)?, fleet.bounds(key)?);
            let mid = std::array::from_fn(|i| f64::from(lo[i] + hi[i] + 1) / 2.0);
            let wide = (0..3)
                .map(|i| f64::from(hi[i] - lo[i] + 1).powi(2))
                .sum::<f64>()
                .sqrt();
            let reach = (wide / 2.0).ceil() as i32 + ROOM;
            let at = pose.point_out(mid).map(|v| v.floor() as i32);
            let span = |i: usize| {
                (at[i] - reach).div_euclid(CHUNK_SIZE)..=(at[i] + reach).div_euclid(CHUNK_SIZE)
            };
            let mut out = BTreeSet::new();
            for x in span(0) {
                for y in span(1) {
                    out.extend(span(2).map(|z| ChunkPos::new(x, y, z)));
                }
            }
            Some(out)
        };
        around().unwrap_or_default()
    }
}
