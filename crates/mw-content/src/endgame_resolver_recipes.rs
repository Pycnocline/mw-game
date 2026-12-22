//! 解析炉部件的生存配方（暂定，待平衡）。
//!
//! 控制器与壳按结构等级取同级的料，三种环的一到三级取三到五级的料。
//! 七级控制器另在终局分档配方里，要吃致密矩阵，这里不重复。

/// `(产出, 份数, 配料)`。
pub(crate) const RESOLVER_RECIPES: &[(&str, u64, crate::endgame_forge_recipes::Inputs)] = &[
    (
        "resolver_controller_t3",
        1,
        &[("casing_t3", 4), ("control_board_t3", 4), ("drive_t3", 2)],
    ),
    (
        "resolver_controller_t4",
        1,
        &[("casing_t4", 4), ("control_board_t4", 4), ("drive_t4", 2)],
    ),
    (
        "resolver_controller_t5",
        1,
        &[("casing_t5", 4), ("control_board_t5", 4), ("drive_t5", 2)],
    ),
    (
        "resolver_controller_t6",
        1,
        &[("casing_t6", 4), ("control_board_t6", 4), ("drive_t6", 2)],
    ),
    (
        "resolver_shell_t3",
        4,
        &[("casing_t3", 2), ("iron_plate", 4)],
    ),
    (
        "resolver_energy_port_t3",
        1,
        &[("casing_t3", 2), ("drive_t3", 1)],
    ),
    (
        "resolver_shell_t4",
        4,
        &[("casing_t4", 2), ("iron_plate", 4)],
    ),
    (
        "resolver_energy_port_t4",
        1,
        &[("casing_t4", 2), ("drive_t4", 1)],
    ),
    (
        "resolver_shell_t5",
        4,
        &[("casing_t5", 2), ("iron_plate", 4)],
    ),
    (
        "resolver_energy_port_t5",
        1,
        &[("casing_t5", 2), ("drive_t5", 1)],
    ),
    (
        "resolver_shell_t6",
        4,
        &[("casing_t6", 2), ("iron_plate", 4)],
    ),
    (
        "resolver_energy_port_t6",
        1,
        &[("casing_t6", 2), ("drive_t6", 1)],
    ),
    (
        "resolver_shell_t7",
        4,
        &[("casing_t7", 2), ("iron_plate", 4)],
    ),
    (
        "resolver_energy_port_t7",
        1,
        &[("casing_t7", 2), ("drive_t7", 1)],
    ),
    (
        "resolver_sample_port",
        1,
        &[("casing_t3", 2), ("actuator_t3", 1)],
    ),
    (
        "resolver_output_port",
        1,
        &[("casing_t3", 2), ("actuator_t3", 1)],
    ),
    (
        "resolver_medium_in",
        1,
        &[("casing_t3", 2), ("actuator_t3", 1)],
    ),
    (
        "resolver_medium_out",
        1,
        &[("casing_t3", 2), ("actuator_t3", 1)],
    ),
    (
        "resolver_compress_ring_t1",
        1,
        &[("casing_t3", 4), ("drive_t3", 2)],
    ),
    (
        "resolver_compress_ring_t2",
        1,
        &[("casing_t4", 4), ("drive_t4", 2)],
    ),
    (
        "resolver_compress_ring_t3",
        1,
        &[("casing_t5", 4), ("drive_t5", 2)],
    ),
    (
        "resolver_lag_ring_t1",
        1,
        &[("casing_t3", 4), ("control_board_t3", 2)],
    ),
    (
        "resolver_lag_ring_t2",
        1,
        &[("casing_t4", 4), ("control_board_t4", 2)],
    ),
    (
        "resolver_lag_ring_t3",
        1,
        &[("casing_t5", 4), ("control_board_t5", 2)],
    ),
    (
        "resolver_stab_ring_t1",
        1,
        &[("casing_t3", 4), ("actuator_t3", 2)],
    ),
    (
        "resolver_stab_ring_t2",
        1,
        &[("casing_t4", 4), ("actuator_t4", 2)],
    ),
    (
        "resolver_stab_ring_t3",
        1,
        &[("casing_t5", 4), ("actuator_t5", 2)],
    ),
];
