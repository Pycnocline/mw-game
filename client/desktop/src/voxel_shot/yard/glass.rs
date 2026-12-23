//! 玻璃的样板：一排各色玻璃墙，后面摆着东西；一间玻璃屋；一池水，隔着玻璃看，也从玻璃底下看；墙前一条水沟映着玻璃。
use super::{fill, Fill};
use mw_play::VoxelGame;

const GLASS: &[Fill] = &[
    ("base:air", [-14, 0, -4], [14, 12, 24]),
    ("base:stone", [-14, -8, -4], [14, -1, 24]),
    ("base:snow", [-14, -1, -4], [14, -1, 24]),
    // 一排玻璃墙，每种两格宽，后面一溜木头和石头。
    ("base:glass", [-9, 0, 12], [-6, 3, 12]),
    ("base:glass_pigmented", [-5, 0, 12], [-3, 3, 12]),
    ("base:deco_glass", [-2, 0, 12], [0, 3, 12]),
    ("base:deco_void_glass_block", [1, 0, 12], [3, 3, 12]),
    ("base:reinforced_glass_t2", [4, 0, 12], [5, 3, 12]),
    ("base:vault_glass", [6, 0, 12], [7, 3, 12]),
    ("base:plant_glass", [8, 0, 12], [9, 3, 12]),
    ("base:planks", [-9, 0, 16], [9, 1, 16]),
    ("base:log", [-7, 0, 15], [-7, 4, 15]),
    ("base:log", [2, 0, 15], [2, 4, 15]),
    ("base:torch_floor", [-4, 2, 16], [-4, 2, 16]),
    // 墙脚下一条水沟，看玻璃的倒影。
    ("base:water", [-9, -3, 9], [9, -1, 11]),
    // 单块的，和两种颜色叠在一起。
    ("base:glass", [-2, 0, 4], [-2, 0, 4]),
    ("base:glass_pigmented", [0, 0, 4], [0, 1, 4]),
    ("base:deco_glass", [0, 0, 6], [0, 1, 6]),
    // 玻璃鱼缸：侧面是玻璃，里面有水，水面盖一半玻璃。
    ("base:glass", [3, 0, 3], [8, 2, 8]),
    ("base:sand", [4, 0, 4], [7, 0, 7]),
    ("base:water", [4, 1, 4], [7, 2, 7]),
    ("base:glass", [4, 3, 4], [5, 3, 7]),
    // 玻璃屋：四面墙和顶都是玻璃，里面有灯和一块木头。
    ("base:glass", [-10, 0, 3], [-5, 3, 8]),
    ("base:air", [-9, 0, 4], [-6, 2, 7]),
    ("base:planks", [-9, 0, 7], [-9, 0, 7]),
    ("base:torch_floor", [-7, 0, 6], [-7, 0, 6]),
];

/// 有缝和无缝并排：左边透明有缝，中间透明无缝，右边各色；近处两排玻璃板，一排有缝一排无缝。
const SEAMS: &[Fill] = &[
    ("base:air", [-14, 0, -4], [16, 12, 44]),
    ("base:stone", [-14, -8, -4], [16, -1, 44]),
    ("base:planks", [-14, 0, 17], [16, 1, 17]),
    // 远处架高的两面，看细边框会不会闪断。
    ("base:stone", [-9, 0, 40], [9, 3, 40]),
    ("base:glass", [-9, 4, 40], [-1, 8, 40]),
    ("base:sheet_glass", [1, 4, 40], [9, 8, 40]),
    ("base:log", [-7, 0, 15], [-7, 4, 15]),
    ("base:log", [1, 0, 15], [1, 4, 15]),
    ("base:glass", [-9, 0, 12], [-5, 3, 12]),
    ("base:sheet_glass", [-3, 0, 12], [1, 3, 12]),
    ("base:sheet_glass", [1, 0, 10], [1, 3, 12]),
    ("base:glass_red", [3, 0, 12], [4, 3, 12]),
    ("base:sheet_glass_red", [5, 0, 12], [6, 3, 12]),
    ("base:sheet_glass_yellow", [7, 0, 12], [8, 3, 12]),
    ("base:sheet_glass_blue", [9, 0, 12], [10, 3, 12]),
    ("base:sheet_glass_green", [11, 0, 12], [12, 3, 12]),
    ("base:stone", [-9, 0, 7], [-9, 2, 7]),
    ("base:glass_pane", [-8, 0, 7], [-5, 2, 7]),
    ("base:stone", [-4, 0, 7], [-4, 2, 7]),
    ("base:sheet_glass_pane", [-3, 0, 7], [0, 2, 7]),
    ("base:sheet_glass_pane", [0, 0, 5], [0, 2, 6]),
    ("base:sheet_glass_pane_orange", [3, 0, 7], [6, 2, 7]),
    ("base:glass_pane_purple", [7, 0, 7], [10, 2, 7]),
];

pub(in crate::voxel_shot) fn glass_seams(game: &mut VoxelGame) {
    fill(game, SEAMS, [0, 0, 0]);
}

pub(in crate::voxel_shot) fn glass(game: &mut VoxelGame) {
    fill(game, GLASS, [0, 0, 0]);
}
