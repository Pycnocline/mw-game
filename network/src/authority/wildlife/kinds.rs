//! 底座的生物种类表。

use super::*;

/// 底座种类接上选装玩法包的种类。
pub(super) fn with_base<'a>(extra: &[(&'a str, ActorSpec)]) -> Vec<(&'a str, ActorSpec)> {
    [
        // 按名称排序，与注册表冻结后的编号一致。
        (mw_transport::BOAT_KIND, vehicles::BOAT_SPEC),
        (mw_transport::CART_KIND, vehicles::CART_SPEC),
        (mw_crew::DRONE_KIND, crew::DRONE_SPEC),
        (mw_crew::TRUCK_KIND, crew::TRUCK_SPEC),
        (mw_transport::MOUNT_KIND, vehicles::MOUNT_SPEC),
        (mw_village::VILLAGER_KIND, village::VILLAGER_SPEC),
        (WANDERER, WANDERER_SPEC),
    ]
    .into_iter()
    .chain(extra.iter().copied())
    .collect()
}
