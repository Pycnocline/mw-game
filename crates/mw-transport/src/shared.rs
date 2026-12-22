//! 单机与联机宿主共用的名称、尺寸与朝向约定。

/// 小船的生物种类名。
pub const BOAT_KIND: &str = "base:boat";
/// 小船的物品标识。
pub const BOAT_ITEM: &str = "boat";
/// 小船实体的半宽，毫米。
pub const BOAT_HALF_WIDTH_MM: i32 = 700;
/// 小船实体的高度，毫米。
pub const BOAT_HEIGHT_MM: i32 = 550;
/// 坐在船里时脚底比船底高多少。
pub const BOAT_SEAT_UP: f32 = 0.1;

/// 矿车的生物种类名。
pub const CART_KIND: &str = "base:cart";
/// 矿车的物品标识。
pub const CART_ITEM: &str = "cart";
/// 矿车实体的半宽，毫米。
pub const CART_HALF_WIDTH_MM: i32 = 450;
/// 矿车实体的高度，毫米。
pub const CART_HEIGHT_MM: i32 = 600;
/// 坐在矿车里时脚底比车底高多少。
pub const CART_SEAT_UP: f32 = 0.1;

/// 上了鞍的坐骑的生物种类名。
pub const MOUNT_KIND: &str = "base:mount";
/// 能上鞍的野生牲畜种类（畜牧玩法包登记）；取下鞍后变回它。
pub const MOUNT_HOST_KIND: &str = "base:animal_dairy";
/// 鞍的物品标识。
pub const SADDLE_ITEM: &str = "saddle";
/// 坐骑实体的半宽，毫米。
pub const MOUNT_HALF_WIDTH_MM: i32 = 450;
/// 坐骑实体的高度，毫米。
pub const MOUNT_HEIGHT_MM: i32 = 1_100;
/// 骑手脚底比坐骑脚底高多少。
pub const MOUNT_SEAT_UP: f32 = 1.1;

/// 载具种类对应的物品标识；不是载具时返回 `None`。
pub fn item_of(kind: &str) -> Option<&'static str> {
    match kind {
        BOAT_KIND => Some(BOAT_ITEM),
        CART_KIND => Some(CART_ITEM),
        MOUNT_KIND => Some(SADDLE_ITEM),
        _ => None,
    }
}

/// 按位移推断船头的实体朝向（毫度，0 朝 +z）。位移太小时保持原朝向；
/// 倒着划时位移与船头相反，取与原朝向接近的那个方向。
pub fn heading_from_motion(old_mdeg: i32, dx: f32, dz: f32) -> i32 {
    if dx.hypot(dz) < 0.05 {
        return old_mdeg;
    }
    let mut deg = dx.atan2(dz).to_degrees();
    let diff = (deg - old_mdeg as f32 / 1000.0).rem_euclid(360.0);
    if (90.0..=270.0).contains(&diff) {
        deg += 180.0;
    }
    (deg.rem_euclid(360.0) * 1000.0).round() as i32 % 360_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_follows_motion_and_keeps_bow_when_reversing() {
        assert_eq!(heading_from_motion(0, 1.0, 0.1), 84_289);
        assert_eq!(heading_from_motion(0, 0.0, -1.0), 0);
        assert_eq!(heading_from_motion(90_000, 0.01, 0.01), 90_000);
    }
}
