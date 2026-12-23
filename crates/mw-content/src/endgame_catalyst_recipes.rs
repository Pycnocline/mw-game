//! 催化熔炉链条的生存配方（暂定，待平衡）：催化液调配器与两级催化前体。
//!
//! 调配器把前体加水调成催化液，那条流体配方在 `data/shell_machines.json`。
//! 前体在装配机做；和熔星炉部件一样只按指定做，不参与自动选料。

/// `(产出, 份数, 配料)`。
pub(crate) const CATALYST_RECIPES: &[(&str, u64, crate::endgame_forge_recipes::Inputs)] = &[
    (
        "catalyst_brewer",
        1,
        &[("casing_t5", 4), ("control_board_t5", 2), ("drive_t5", 2)],
    ),
    (
        "catalyst_precursor_t6",
        1,
        &[("red_crystal", 2), ("powder_sulfur", 2), ("tube_resin", 1)],
    ),
    (
        "catalyst_precursor_t7",
        1,
        &[("catalyst_precursor_t6", 1), ("stellar_particle", 1)],
    ),
];
