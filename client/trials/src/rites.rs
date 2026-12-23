//! 仪式祭台：正前方一座祭台，外面摆好半径 7 的法阵，里面是花草和一片刚种下的小麦。

use crate::scenes::{at, id, stand};
use mw_play::VoxelGame;
use mw_showcase::ctx::{put, settle};

/// 祭台相对出生点往北几格。
const ALTAR_Z: i32 = -10;
/// 法阵半径。
const RADIUS: i32 = 7;
/// 祭台旁供储量评分的植物，每种一排六株。
const PLANTS: [(&str, i32); 4] = [
    ("flower_red", -2),
    ("flower_yellow", -1),
    ("flower_blue", 1),
    ("fern", 2),
];

fn place(game: &mut VoxelGame, x: i32, z: i32, name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, at(x, 1, ALTAR_Z + z), block)
}

pub(crate) fn build(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 先摆植物和刻线，祭台放下时第一轮扫描就看得到。
    for (name, z) in PLANTS {
        for x in (-4..=4).filter(|x| (2..=4).contains(&i32::abs(*x))) {
            place(game, x, z, name)?;
        }
    }
    for x in -RADIUS..=RADIUS {
        for z in -RADIUS..=RADIUS {
            if f64::from(x * x + z * z).sqrt().round() == f64::from(RADIUS) {
                place(game, x, z, "ritual_circle_mark")?;
            }
        }
    }
    for x in -3..=3 {
        for z in [-5, -4] {
            place(game, x, z, "crop_wheat_s1")?;
        }
    }
    place(game, 0, 0, "ritual_altar")?;
    settle(game, 30);
    stand(game, 0, ALTAR_Z + 4)
}
