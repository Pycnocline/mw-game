//! 暂定数值，待平衡：集中放这里，改数值只动这一个文件。

use mw_reactor::fusion::Recipe;

/// 聚变环每批的配方：甲、乙聚变料各 10 毫升，两秒出 10 毫升热等离子。待平衡。
pub const FUSION_RECIPE: Recipe = Recipe {
    in_a_ml: 10,
    in_b_ml: 10,
    time_ms: 2_000,
    plasma_ml: 10,
};

/// 一个堆芯蒸汽口每秒最多带走的热。100 热烧出 200 毫升蒸汽，正好是一台铁叶轮汽轮机的最佳进汽。待平衡。
pub const STEAM_PORT_HEAT_PER_S: u64 = 100;
/// 每 1 热烧出的蒸汽毫升数，用掉同样多的水。与锅炉同一把尺子：砖砌锅炉效率 75%，1 热出 1.5 毫升，
/// 蒸汽口直接贴着堆壳，按 100% 算。待平衡。
pub const STEAM_ML_PER_HEAT: u64 = 2;
/// 整机机组的 1 单位余热能把几毫升冷水烧成温水。待平衡。
pub const WARM_ML_PER_UNIT: u64 = 1;
/// 一件大堆芯燃料组件由几根新燃料棒拼成，烧完退回同样多的乏燃料棒。待平衡。
pub const RODS_PER_ASSEMBLY: u64 = 9;
/// 池式大堆芯不在合格的反应堆厂房里时，功率最多开到千分之几（暂定）。
pub const UNSHELTERED_PERMILLE: u64 = 250;
