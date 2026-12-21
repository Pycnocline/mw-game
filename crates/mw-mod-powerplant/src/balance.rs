//! 暂定数值，待平衡：集中放这里，改数值只动这一个文件。

use mw_reactor::fusion::Recipe;

/// 聚变环每批的配方：甲、乙聚变料各 10 毫升，两秒出 10 毫升热等离子。待平衡。
pub const FUSION_RECIPE: Recipe = Recipe {
    in_a_ml: 10,
    in_b_ml: 10,
    time_ms: 2_000,
    plasma_ml: 10,
};
