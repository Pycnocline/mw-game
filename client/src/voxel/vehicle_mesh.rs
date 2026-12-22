//! 载具的盒子模型：船底、两侧船舷、首尾横板，按朝向旋转。

use crate::voxel::actors::ActorRenderInstance;
use crate::voxel::drops::push_box;
use crate::voxel::mesh::MeshPart;

/// 用实体网格画成小船的种类名。
pub const BOAT_KIND: &str = "base:boat";

/// 把一条船推入 `part`；`feet` 是船底中心（区块内坐标），尺寸取实例的半宽与高度。
pub fn push_boat(
    part: &mut MeshPart,
    feet: [f32; 3],
    a: &ActorRenderInstance,
    tile: u16,
    light: [u8; 2],
) {
    let (w, h) = (a.half_width, a.height);
    let (s, c) = a.yaw.sin_cos();
    // 局部坐标：x 向右，z 向船头。
    let mut add = |x: f32, y: f32, z: f32, half: [f32; 3]| {
        let centre = [
            feet[0] + x * c + z * s,
            feet[1] + y,
            feet[2] - x * s + z * c,
        ];
        push_box(part, centre, half, a.yaw, [tile; 6], light);
    };
    let (beam, length, wall) = (w * 0.8, w * 1.3, 0.07);
    add(0.0, wall, 0.0, [beam, wall, length]);
    for side in [-1.0, 1.0] {
        add(side * (beam - wall), h * 0.55, 0.0, [wall, h * 0.4, length]);
    }
    add(
        0.0,
        h * 0.55,
        length - wall,
        [beam - 2.0 * wall, h * 0.4, wall],
    );
    add(
        0.0,
        h * 0.55,
        -length + wall,
        [beam - 2.0 * wall, h * 0.4, wall],
    );
    // 船头尖角。
    add(
        0.0,
        h * 0.6,
        length + wall * 2.0,
        [beam * 0.5, h * 0.3, wall * 2.0],
    );
}

/// 用实体网格画成坐骑的种类名。
pub const MOUNT_KIND: &str = "base:mount";

/// 把一只上了鞍的坐骑推入 `part`：四条腿、躯干、头和鞍垫。
pub fn push_mount(
    part: &mut MeshPart,
    feet: [f32; 3],
    a: &ActorRenderInstance,
    tile: u16,
    light: [u8; 2],
) {
    let (w, h) = (a.half_width, a.height);
    let (s, c) = a.yaw.sin_cos();
    let mut add = |x: f32, y: f32, z: f32, half: [f32; 3]| {
        let centre = [
            feet[0] + x * c + z * s,
            feet[1] + y,
            feet[2] - x * s + z * c,
        ];
        push_box(part, centre, half, a.yaw, [tile; 6], light);
    };
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            add(x * w * 0.55, h * 0.22, z * w * 0.9, [0.1, h * 0.22, 0.1]);
        }
    }
    add(0.0, h * 0.68, 0.0, [w * 0.75, h * 0.24, w * 1.2]);
    add(0.0, h * 1.0, w * 1.45, [w * 0.4, h * 0.2, w * 0.35]);
    // 鞍垫。
    add(0.0, h * 0.95, -w * 0.1, [w * 0.55, h * 0.06, w * 0.5]);
}

/// 用实体网格画成矿车的种类名。
pub const CART_KIND: &str = "base:cart";

/// 把一辆矿车推入 `part`：车底、四面车帮与四个轮子。
pub fn push_cart(
    part: &mut MeshPart,
    feet: [f32; 3],
    a: &ActorRenderInstance,
    tile: u16,
    light: [u8; 2],
) {
    let (w, h) = (a.half_width, a.height);
    let (s, c) = a.yaw.sin_cos();
    let mut add = |x: f32, y: f32, z: f32, half: [f32; 3]| {
        let centre = [
            feet[0] + x * c + z * s,
            feet[1] + y,
            feet[2] - x * s + z * c,
        ];
        push_box(part, centre, half, a.yaw, [tile; 6], light);
    };
    let (beam, length, wall) = (w * 0.85, w * 1.1, 0.06);
    add(0.0, 0.15, 0.0, [beam, wall, length]);
    for side in [-1.0, 1.0] {
        add(side * (beam - wall), h * 0.65, 0.0, [wall, h * 0.3, length]);
        add(
            0.0,
            h * 0.65,
            side * (length - wall),
            [beam - 2.0 * wall, h * 0.3, wall],
        );
        for end in [-1.0, 1.0] {
            add(
                side * beam * 0.8,
                0.07,
                end * length * 0.65,
                [0.05, 0.07, 0.1],
            );
        }
    }
}
