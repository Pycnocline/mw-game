//! 催化熔炉能炼什么（暂定数值）。只讲配料和用液，与结构外形无关，换大外形时原样沿用。

/// 一种炼法。
pub struct CatalystSmelt {
    /// 一批的配料。
    pub inputs: &'static [(&'static str, u32)],
    /// 一批的产物与数量。
    pub output: (&'static str, u32),
    /// 催化液与残液的流体键。
    pub fluids: [&'static str; 2],
    /// 至少要几档线圈。
    pub coil: u8,
}

/// 全部炼法。料口里同时够几种时取靠前的。
pub const CATALYST_SMELTS: [CatalystSmelt; 2] = [
    // 原初合金：星熔合金锭加六个族各一枚致密核。
    CatalystSmelt {
        inputs: &[
            ("stellar_alloy_ingot", 4),
            ("dense_core_iron", 1),
            ("dense_core_gold", 1),
            ("dense_core_quartz", 1),
            ("dense_core_sulfur", 1),
            ("dense_core_resin", 1),
            ("dense_core_coal", 1),
        ],
        output: ("primal_alloy_ingot", 1),
        fluids: ["catalyst_fluid_t7", "catalyst_residue_t7"],
        coil: 7,
    },
    CatalystSmelt {
        inputs: &[
            ("ingot_tungsten", 4),
            ("ingot_titanium", 4),
            ("ingot_nickel", 2),
        ],
        output: ("catalyst_alloy_ingot", 8),
        fluids: ["catalyst_fluid_t6", "catalyst_residue_t6"],
        coil: 6,
    },
];
