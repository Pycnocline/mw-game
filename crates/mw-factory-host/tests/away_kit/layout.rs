//! 七种跨区块设备的摆法：每台都至少跨一条区块边界。

use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeMap;

pub const ARRAY: BlockPos = BlockPos::new(14, 4, 8);
pub const SMELTER: BlockPos = BlockPos::new(30, 4, 8);
pub const BURNER: BlockPos = BlockPos::new(42, 12, 8);
pub const CORE: BlockPos = BlockPos::new(8, 6, 28);
pub const TOWER: BlockPos = BlockPos::new(24, 12, 24);
pub const TURBINE: BlockPos = BlockPos::new(40, 5, 28);
pub const KILN: BlockPos = BlockPos::new(54, 4, 16);
pub const ALL: [BlockPos; 7] = [ARRAY, SMELTER, BURNER, CORE, TOWER, TURBINE, KILN];

/// 场景占的全部区块，4 × 2 × 3。
pub fn chunks() -> impl Iterator<Item = ChunkPos> {
    (0..4).flat_map(|x| (0..2).flat_map(move |y| (0..3).map(move |z| ChunkPos::new(x, y, z))))
}

/// 全部设备的方块：绝对位置与名字，后写的盖住先写的。
pub fn layout() -> BTreeMap<BlockPos, &'static str> {
    let mut out = BTreeMap::new();
    let mut put = |o: BlockPos, d: [i32; 3], name| {
        out.insert(o.offset(d), name);
    };
    // 储能阵列：两节一代单元，第二节在东边的区块里。
    for k in 1..=2 {
        put(ARRAY, [k, 0, 0], "array_cell_t3");
        for d in [[k, 1, 0], [k, -1, 0], [k, 0, -1], [k, 0, 1]] {
            put(ARRAY, d, "structure_shell_t3");
        }
    }
    for d in [[0, 1, 0], [0, -1, 0], [0, 0, -1], [3, 0, 0]] {
        put(ARRAY, d, "structure_shell_t3");
    }
    put(ARRAY, [0, 0, 0], "storage_array_controller");
    put(ARRAY, [0, 0, 1], "energy_port_t3_w1");
    // 冶炼炉：三节炉膛，出料口在东边的区块里。
    for k in 1..=3 {
        put(SMELTER, [k, 0, 0], "smelter_chamber");
        for d in [[k, 1, 0], [k, -1, 0], [k, 0, 1], [k, 0, -1]] {
            put(SMELTER, d, "shell_t1");
        }
    }
    for (d, name) in [
        ([0, 0, 0], "smelter_controller_t1"),
        ([0, -1, 0], "shell_t1"),
        ([0, 1, 0], "port_fluid_in_t1"),
        ([0, 0, -1], "port_item_in"),
        ([0, 0, 1], "port_energy_t1"),
        ([4, 0, 0], "port_item_out"),
        ([0, 0, 2], "cable"),
        ([0, 0, 3], "generator"),
    ] {
        put(SMELTER, d, name);
    }
    // 焚烧炉：烟囱顶伸进上面的区块。
    for x in -1..=1 {
        for y in -1..=4 {
            for z in 0..=2 {
                if (x, y, z) != (0, 0, 1) && (y <= 1 || (x, z) == (0, 2)) {
                    put(BURNER, [x, y, z], "incinerator_large_liner_t3");
                }
            }
        }
    }
    put(BURNER, [0, 0, 0], "incinerator_large_controller_t3");
    put(BURNER, [-1, 0, 1], "port_item_in");
    put(BURNER, [0, -1, 1], "port_item_out");
    put(BURNER, [1, 0, 1], "port_energy_t3");
    put(BURNER, [0, 0, 2], "port_energy_t3");
    // 裂变堆芯：堆芯井跨在两个区块上，燃料棒分在两边。
    for x in -3i32..=3 {
        for y in -1..=1 {
            for z in 0..=6 {
                if y == -1 || x.abs() == 3 || z == 0 || z == 6 {
                    put(CORE, [x, y, z], "fission_core_casing_t3");
                }
            }
        }
    }
    for (x, z) in [(-3, 0), (-3, 6), (3, 0), (3, 6)] {
        put(CORE, [x, 2, z], "fission_core_casing_t3");
    }
    put(CORE, [0, 0, 0], "fission_core_controller_t3");
    put(CORE, [3, 0, 3], "port_energy_t3");
    put(CORE, [-3, 0, 3], "port_energy_t3");
    put(CORE, [0, 0, 3], "fission_fuel_rod");
    put(CORE, [0, 0, 4], "fission_fuel_rod");
    put(CORE, [1, 0, 4], "fission_moderator");
    // 储能塔：五层，上面几层在上面的区块里。
    for d in [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1]] {
        put(TOWER, d, "vault_shell");
    }
    for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        put(TOWER, d, "vault_stabilizer");
    }
    put(TOWER, [0, 0, 0], "vault_core");
    put(TOWER, [0, -1, 0], "vault_port_t5");
    for (y, name) in (1..).zip([
        "vault_layer_t1",
        "vault_layer_t2",
        "vault_layer_t3",
        "vault_layer_t4",
        "vault_layer_t5",
    ]) {
        put(TOWER, [0, y, 0], name);
    }
    // 汽轮机：沿 z 六格，跨两个区块。
    for x in -1..=1 {
        for y in -1..=1 {
            for z in 0..=5 {
                if x != 0 || y != 0 {
                    put(TURBINE, [x, y, z], "shell_t1");
                }
            }
        }
    }
    put(TURBINE, [0, 0, 0], "turbine_controller_t3");
    put(TURBINE, [0, 0, 5], "turbine_steam_inlet_t3");
    put(TURBINE, [0, -1, 3], "turbine_condensate_outlet_t3");
    put(TURBINE, [-1, 0, 3], "port_energy_t3");
    put(TURBINE, [1, 0, 3], "port_energy_t3");
    // 窑：外壁伸进北边的区块。
    for d in mw_mod_structure::kiln_bricks() {
        put(KILN, d, "kiln_brick");
    }
    put(KILN, [0, 0, 0], "kiln_ctrl");
    put(KILN, [-1, 0, 0], "kiln_port");
    put(KILN, [-2, 0, 0], "cable");
    put(KILN, [-3, 0, 0], "generator");
    out
}
