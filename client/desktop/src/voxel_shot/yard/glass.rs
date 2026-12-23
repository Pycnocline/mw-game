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

pub(in crate::voxel_shot) fn glass(game: &mut VoxelGame) {
    fill(game, GLASS, [0, 0, 0]);
}
