//! 大型发电设备的结构蓝图（暂定布局，待设计）：大型焚烧炉、大型汽轮机、裂变堆芯、富集燃料堆与聚变环，
//! 以及厂房尺寸的池式大堆芯、整机汽轮机组、乏燃料水池与干式贮存场。
//!
//! 分片只给出控制器、外壳、端口方块的名字与数值，没有给格子布局，所以各设备的格子布局都是暂定的最小结构，
//! 写在各设备的文件开头。共同约定：
//!
//! - 控制器在原点，设备“朝北”，识别时四个水平朝向都试；
//! - 口位置既可放口方块也可放外壳（“壳格兼作口位”），不放口方块就仍是外壳。蓝图检查把这些格都记为口位置，
//!   调用方按方块名区分真口和外壳；
//! - 外壳不限档位的用通用外壳 `base:shell_t1..t7`；分片有专用外壳的设备（焚烧炉内衬、堆壳）只收专用外壳；
//! - 能量口 `base:port_energy_t1..t7` 不限档位，实际供电档位取控制器与能量口中较低者，口数乘单口上限。
//!
//! 蓝图只回答“成没成形、口在哪”，成形后设备做什么由接线模块 `mw-mod-powerplant` 负责。

mod basin;
mod brick_boiler;
mod dry_store;
mod enriched;
mod fission;
mod fusion;
mod grand_turbine;
mod hall;
mod incinerator;
mod parts;
mod piston;
mod plan;
mod pool;
mod turbine;

pub use basin::{basin_blueprint_json, BASIN_ID};
pub use brick_boiler::{brick_boiler_blueprint_json, BRICK_BOILER_ID};
pub use dry_store::{dry_store_blueprint_json, CASK_BLOCK, DRY_STORE_ID};
pub use enriched::{
    enriched_blueprint_json, BOOSTER_BLOCK, COOLANT_BLOCK, ENRICHED_ID, WASTE_BLOCK,
};
pub use fission::{
    fission_blueprint_json, well_cell, COOLANT_CELL_BLOCK, FISSION_ID, FISSION_ROD_BLOCK,
    FISSION_ROWS, FISSION_STEAM_CELLS, FISSION_WATER_CELL, MODERATOR_BLOCK, PLATING_BLOCK,
    SINK_BLOCK, STEAM_PORT_BLOCK,
};
pub use fusion::{
    fusion_blueprint_json, fusion_magnet_blocks, plasma_blueprint_json, FUEL_PORT_BLOCK, FUSION_ID,
    FUSION_MAGNET_CELLS, PLASMA_ID, PLASMA_PORT_BLOCK, TURBINE_CASING_BLOCK,
};
pub use grand_turbine::{grand_turbine_blueprint_json, FLUID_OUT_PREFIX, GRAND_TURBINE_ID};
pub use hall::{hall_cells, HallCell};
pub use incinerator::{incinerator_blueprint_json, INCINERATOR_ID};
pub use parts::{PlantPart, PLANT_PARTS};
pub use piston::{piston_blueprint_json, PISTON_CONTROLLERS, PISTON_ID};
pub use plan::{tiers, WINDOW};
pub use pool::{pool_blueprint_json, FLUID_IN_PREFIX, POOL_GRID_BLOCK, POOL_ID};
pub use turbine::{turbine_blueprint_json, INLET_BLOCK, OUTLET_BLOCK, TURBINE_ID, VALVE_BLOCK};

/// 通用外壳方块名前缀，加 `_t1` 至 `_t7`。
pub const SHELL_PREFIX: &str = "base:shell";
/// 能量口方块名前缀，加 `_t1` 至 `_t7`。
pub const ENERGY_PORT_PREFIX: &str = "base:port_energy";
/// 物料入口方块。
pub const ITEM_IN_BLOCK: &str = "base:port_item_in";
/// 出料口方块。
pub const ITEM_OUT_BLOCK: &str = "base:port_item_out";
/// 一档流体入口方块（通用）。
pub const FLUID_IN_BLOCK: &str = "base:port_fluid_in_t1";

/// 一份蓝图的用途：蓝图 JSON 与它用到的全部方块名。
pub struct PlantBlueprint {
    /// 蓝图编号。
    pub id: &'static str,
    /// 蓝图 JSON，格式同 `Blueprint::from_json`。
    pub json: String,
    /// 蓝图用到的方块名，含控制器。
    pub blocks: Vec<String>,
}

/// 全部发电设备的蓝图，顺序固定。
pub fn power_plant_blueprints() -> Vec<PlantBlueprint> {
    vec![
        PlantBlueprint {
            id: INCINERATOR_ID,
            json: incinerator_blueprint_json(),
            blocks: incinerator::block_names(),
        },
        PlantBlueprint {
            id: TURBINE_ID,
            json: turbine_blueprint_json(),
            blocks: turbine::block_names(),
        },
        PlantBlueprint {
            id: FISSION_ID,
            json: fission_blueprint_json(),
            blocks: fission::block_names(),
        },
        PlantBlueprint {
            id: ENRICHED_ID,
            json: enriched_blueprint_json(),
            blocks: enriched::block_names(),
        },
        PlantBlueprint {
            id: FUSION_ID,
            json: fusion_blueprint_json(),
            blocks: fusion::ring_block_names(),
        },
        PlantBlueprint {
            id: PLASMA_ID,
            json: plasma_blueprint_json(),
            blocks: fusion::plasma_block_names(),
        },
        PlantBlueprint {
            id: POOL_ID,
            json: pool_blueprint_json(),
            blocks: pool::block_names(),
        },
        PlantBlueprint {
            id: GRAND_TURBINE_ID,
            json: grand_turbine_blueprint_json(),
            blocks: grand_turbine::block_names(),
        },
        PlantBlueprint {
            id: BASIN_ID,
            json: basin_blueprint_json(),
            blocks: basin::block_names(),
        },
        PlantBlueprint {
            id: DRY_STORE_ID,
            json: dry_store_blueprint_json(),
            blocks: dry_store::block_names(),
        },
        PlantBlueprint {
            id: BRICK_BOILER_ID,
            json: brick_boiler_blueprint_json(),
            blocks: brick_boiler::block_names(),
        },
        PlantBlueprint {
            id: PISTON_ID,
            json: piston_blueprint_json(),
            blocks: piston::block_names(),
        },
    ]
}
