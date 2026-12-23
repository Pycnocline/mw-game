//! 材质样板小院：草坡、断崖、墙、树和常用设备摆在玩家南边，同一机位换材质包就能对比。
//! 另有方块陈列架：按名单一阶一阶排开，成批换贴图时逐个核对。

use std::env;

use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry};

mod glass;
mod ice;
pub(super) use glass::{glass, glass_seams};
pub(super) use ice::{ice, ice_lake};

/// 一组方块：名称，起点与终点（含两端），相对玩家脚下，`z` 向南。
type Fill = (&'static str, [i32; 3], [i32; 3]);

/// 按顺序填，后面的盖住前面的。
const YARD: &[Fill] = &[
    ("base:air", [-10, 0, -2], [11, 9, 16]),
    ("base:grass", [-10, -1, -2], [11, -1, 16]),
    // 右侧草坡一级一级升，左边留出两级断崖。
    ("base:dirt", [-10, 0, 7], [-4, 0, 16]),
    ("base:grass", [-10, 0, 5], [-4, 0, 6]),
    ("base:grass", [-10, 1, 7], [-4, 1, 16]),
    ("base:dirt", [-3, -1, 3], [2, -1, 4]),
    // 墙：石头、木板，原木立柱。
    ("base:stone", [3, 0, 9], [8, 3, 9]),
    ("base:planks", [-3, 0, 9], [2, 3, 9]),
    ("base:log", [-3, 0, 9], [-3, 4, 9]),
    ("base:log", [3, 0, 9], [3, 4, 9]),
    ("base:log", [8, 0, 9], [8, 4, 9]),
    ("base:planks", [-2, -1, 6], [7, -1, 8]),
    // 设备。
    ("base:workbench", [0, 0, 7], [0, 0, 7]),
    ("base:chest", [2, 0, 7], [2, 0, 7]),
    ("base:furnace", [5, 0, 7], [5, 0, 7]),
    ("base:ladder_wood", [7, 0, 8], [7, 3, 8]),
    ("base:torch_south", [1, 2, 8], [1, 2, 8]),
    ("base:torch_south", [5, 2, 8], [5, 2, 8]),
    ("base:torch_floor", [9, 0, 6], [9, 0, 6]),
    // 树。
    ("base:leaves", [-9, 4, 8], [-5, 5, 12]),
    ("base:leaves", [-8, 6, 9], [-6, 7, 11]),
    ("base:log", [-7, 2, 10], [-7, 6, 10]),
];

/// 在玩家南边搭好小院，整体偏西三格，让设备落在画面中间。
pub(super) fn build(game: &mut VoxelGame) {
    fill(game, YARD, [-3, 0, 1]);
}

fn fill(game: &mut VoxelGame, fills: &[Fill], shift: [i32; 3]) {
    let at = game.player().body.pos.floor().as_ivec3() + glam::IVec3::from(shift);
    for (name, lo, hi) in fills {
        let id = match *name {
            "base:air" => BlockId(0),
            _ => match game.registry().lookup(name) {
                Some(id) => id,
                None => {
                    eprintln!("没有方块 {name}");
                    continue;
                }
            },
        };
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    game.set_block(BlockPos::new(at.x + x, at.y + y, at.z + z), id);
                }
            }
        }
    }
}

/// 材质样板：地面一条条铺不同材质，西边立一面墙，中间种一丛花草。朝南拍逆光的地面反光，朝西拍墙面凹凸。
const SURFACES: &[Fill] = &[
    ("base:air", [-9, 0, -4], [20, 9, 18]),
    ("base:dirt", [-9, -3, -4], [20, -2, 18]),
    ("base:grass", [-9, -1, -4], [20, -1, 18]),
    ("base:planks", [-6, -1, 0], [-4, -1, 14]),
    ("base:deco_stone_brick", [-3, -1, 0], [-1, -1, 14]),
    ("base:iron_block", [0, -1, 0], [1, -1, 14]),
    ("base:sand", [2, -1, 0], [3, -1, 14]),
    ("base:stone", [-7, 0, 0], [-7, 3, 1]),
    ("base:deco_stone_brick", [-7, 0, 2], [-7, 3, 4]),
    ("base:planks", [-7, 0, 5], [-7, 3, 6]),
    ("base:iron_block", [-7, 0, 7], [-7, 3, 8]),
    ("base:industrial_lamp", [-7, 2, 9], [-7, 2, 9]),
    ("base:generator", [-7, 1, 9], [-7, 1, 9]),
    ("base:silt", [-7, 0, 9], [-7, 0, 9]),
    ("base:tall_grass", [6, 0, 1], [14, 0, 5]),
    ("base:flower_red", [5, 0, 2], [6, 0, 3]),
    ("base:lavender", [7, 0, 6], [12, 0, 8]),
    ("base:leaves", [8, 1, 11], [11, 4, 13]),
];

/// 摆好材质样板。
pub(super) fn surfaces(game: &mut VoxelGame) {
    fill(game, SURFACES, [0, 0, 0]);
}

/// 陈列架每阶摆几个。
const PER_STEP: i32 = 13;

/// `MW_DEMO=blocks`：把 `MW_BLOCKS` 里逗号分隔的方块名（不带前缀）摆在南边，每阶高一格、退一格。
pub(super) fn gallery(game: &mut VoxelGame) {
    let names = env::var("MW_BLOCKS").unwrap_or_default();
    let at = game.player().body.pos.floor().as_ivec3();
    for y in -1..12 {
        for z in 1..20 {
            for x in -PER_STEP..=PER_STEP {
                game.set_block(BlockPos::new(at.x + x, at.y + y, at.z + z), BlockId(0));
            }
        }
    }
    let base = game.registry().lookup("base:snow").unwrap_or(BlockId(0));
    for (i, name) in names.split(',').filter(|n| !n.is_empty()).enumerate() {
        let (column, step) = (i as i32 % PER_STEP, i as i32 / PER_STEP);
        // 每个占一格、隔一格，南北都能看到侧面。
        let x = at.x + (PER_STEP / 2 - column) * 2;
        let (y, z) = (at.y + step, at.z + 9 + step);
        game.set_block(BlockPos::new(x, y - 1, z), base);
        let Some(id) = game.registry().lookup(&format!("base:{name}")) else {
            eprintln!("没有方块 {name}");
            continue;
        };
        game.set_block(BlockPos::new(x, y, z), id);
    }
}
