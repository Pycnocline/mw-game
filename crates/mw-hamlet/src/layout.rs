//! 村子每一格是什么。

use crate::{Site, RADIUS};

/// 村子用到的方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 空气。
    Air,
    /// 草地。
    Grass,
    /// 草地下的土。
    Dirt,
    /// 原木。
    Log,
    /// 木板。
    Planks,
    /// 碎石。
    Cobble,
    /// 玻璃。
    Glass,
    /// 灯笼。
    Lantern,
    /// 水。
    Water,
}

/// 三间屋子的中心相对井的偏移，和门朝向（指向井）。
const HOUSES: [([i64; 2], [i64; 2]); 3] =
    [([-6, -5], [0, 1]), ([6, -5], [0, 1]), ([0, 7], [0, -1])];
/// 屋子半宽：5×5。
const HALF: i64 = 2;
/// 整平时清到地面以上多少格（树和土坡一起清掉）。
const HEADROOM: i64 = 8;
/// 地面以下垫多少格。
const FOOTING: i64 = 3;

fn house(dx: i64, dy: i64, dz: i64, door: [i64; 2]) -> Cell {
    let edge = dx.abs() == HALF || dz.abs() == HALF;
    match dy {
        0 => Cell::Cobble,
        1..=3 if dx.abs() == HALF && dz.abs() == HALF => Cell::Log,
        1..=2 if dx == door[0] * HALF && dz == door[1] * HALF => Cell::Air,
        2 if edge && (dx == 0 || dz == 0) => Cell::Glass,
        1..=3 if edge => Cell::Planks,
        // 灯笼放在离门远的屋角。
        1 if dx == -1 && dz == -door[1] => Cell::Lantern,
        4 => Cell::Planks,
        5 if dx.abs() < HALF && dz.abs() < HALF => Cell::Planks,
        _ => Cell::Air,
    }
}

/// 这一格在村子里是什么；`None` 保留原地形。
pub fn block_at(s: &Site, x: i64, y: i64, z: i64) -> Option<Cell> {
    let (dx, dy, dz) = (x - s.x, y - s.y, z - s.z);
    if dx.abs() > RADIUS || dz.abs() > RADIUS || !(-FOOTING..=HEADROOM).contains(&dy) {
        return None;
    }
    // 井：一圈碎石围着一格水。
    if dx.abs() <= 1 && dz.abs() <= 1 {
        match (dx, dy, dz) {
            (0, 0, 0) => return Some(Cell::Water),
            (0, -1, 0) => return Some(Cell::Cobble),
            (0, 1, 0) => return Some(Cell::Air),
            (_, 1, _) => return Some(Cell::Cobble),
            _ => {}
        }
    }
    for ([hx, hz], door) in HOUSES {
        let (lx, lz) = (dx - hx, dz - hz);
        if lx.abs() <= HALF && lz.abs() <= HALF && dy >= 0 {
            return Some(house(lx, dy, lz, door));
        }
    }
    Some(match dy {
        0 => Cell::Grass,
        d if d < 0 => Cell::Dirt,
        _ => Cell::Air,
    })
}

/// 三位村民的落脚点：各自门外两格的地面上。
pub fn residents(s: &Site) -> [[i64; 3]; 3] {
    HOUSES.map(|([hx, hz], door)| {
        let step = HALF + 1;
        [
            s.x + hx + door[0] * step,
            s.y + 1,
            s.z + hz + door[1] * step,
        ]
    })
}

/// 井心的水和井沿的一块碎石：两处都对得上，才认为这里确实生成过村子。
pub fn landmarks(s: &Site) -> [([i64; 3], Cell); 2] {
    [
        ([s.x, s.y, s.z], Cell::Water),
        ([s.x + 1, s.y + 1, s.z], Cell::Cobble),
    ]
}
