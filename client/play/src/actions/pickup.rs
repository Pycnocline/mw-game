//! 靠近玩家身体的掉落自动变成拾取请求。

use super::{Action, Req, Tag};
use glam::Vec3;
use mw_mod_drops::{DropsRead, DropsSystem};

/// 身体中心到掉落的拾取半径，米。与 `mw-drops` 默认的 `pickup_radius` 一致。
const PICKUP_RADIUS: f32 = 0.5;
/// 身体中心在眼睛下方多少米。
const BODY_BELOW_EYE: f32 = 0.7;

/// 身体中心的位置。
pub(crate) fn body(eye: Vec3) -> Vec3 {
    eye - Vec3::Y * BODY_BELOW_EYE
}

/// 冷却已过且在拾取半径内的掉落，按编号升序各给一条拾取请求。
pub(crate) fn scan(drops: &DropsSystem, eye: Vec3) -> Vec<Req> {
    if drops.iter().next().is_none() {
        return Vec::new();
    }
    drops
        .near(body(eye).to_array(), PICKUP_RADIUS)
        .into_iter()
        .filter(|pile| pile.delay_ms == 0)
        .map(|pile| Req {
            action: Action::Pickup { drop_id: pile.id },
            tag: Tag::Auto,
        })
        .collect()
}
