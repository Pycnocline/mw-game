//! 工厂线宿主胶水：把工业（机器、电网）、管线、储罐、多方块结构与热力站点收归同一份运行态。
//!
//! 单机（`mw-play`）与独立服务端（`mw-network`）共用本包，规则只写一次；宿主只负责喂世界事件、
//! 按游戏时间推进、存取存档域。本包是编排层（与 `mw-actions`、`mw-packs` 同层）：可依赖接线模块
//! 与规则库，反向不可；不含窗口、网络或图形，也不依赖宿主的箱子实现，箱子经 `ChestAccess` 接入。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod aboard;
mod alarms;
mod arrow_spec;
mod blueprints;
mod camera;
mod camera_power;
mod camera_view;
mod card;
mod cargo_mark;
mod cart_mark;
mod chest_sync;
mod chunks;
mod circuit_link;
mod compute;
mod configure;
mod configure_route;
mod controllers;
mod conveyor_run;
mod core_sample;
mod cover_text;
mod craft_pump;
mod crank;
mod creative_use;
mod current;
mod docks;
mod domains;
mod drive;
mod drive_chests;
mod endgame_drain;
mod endgame_state;
mod face_mark;
pub mod frequency;
mod fuel;
mod hall_print;
mod industry;
mod inline_host;
mod label_spec;
mod lone;
mod machine_window;
mod meter_log;
mod monitor;
mod motion;
mod outage;
mod pipe_cycle;
mod pipe_window;
mod pipes_run;
mod plan_sheet;
mod plant_host;
mod plant_reason;
mod plants;
mod power_view;
mod priority_use;
mod pump_drive;
mod pumped_store;
mod recipe_api;
mod remote_use;
mod residency;
mod rigs;
mod rules;
pub use card::{SideTank, StorageCard};
pub use docks::DockSpot;
pub use label_spec::{label_item, parse_label, LabelMarks, MAX_LABEL_CELLS, MAX_LABEL_LOOKS};
pub use mw_filter::SCRIPT_PREFIX;
pub use mw_logistics::tag_look::TagLook;
pub use rules::select_rule;
mod save;
mod seaport;
mod ship_mark;
mod site_family;
mod site_fluid;
mod site_generation;
mod site_hand;
mod site_host;
mod site_power;
mod site_prefix;
mod site_press;
mod site_specimen;
mod site_spill;
mod site_stock;
mod site_store;
mod site_supply;
mod slices;
mod source;
mod spectacle;
mod state;
mod state_save;
mod station_view;
mod structure_shapes;
mod switch_use;
mod tank_window;
mod tool_use;
mod use_block;
mod vacuum;
mod window;
mod window_codec;
mod world_pump;

pub use arrow_spec::{arrow_item, parse_arrow};
pub use blueprints::structure_blueprints;
pub use camera_view::camera_volume;
pub use cargo_mark::{item_color, CargoMark};
pub use cart_mark::{CartMark, WorkshopMarks};
pub use chest_sync::{ChestSource, ChestSync, SourceSlot, WriteBack};
pub use circuit_link::CircuitLinks;
pub use core_sample::{core_sample, CORE_SAMPLE_COUNT};
pub use current::{charge_port, Current, DOCK_POWER, MOTOR_DRAW};
pub use domains::{ENDGAME_SITE, RESOLVER, SMELTER_IO, THERMAL, VAULT_TOWER};
pub use face_mark::FaceMark;
pub use fuel::GeneratorFuel;
pub use hall_print::{hall_prints_of, hall_turn, HallPlan, HallPrint, PrintCell, HALL_PRINTS};
pub use industry::Industry;
pub use machine_window::{
    GeneratorWindow, MachineWindow, MissingRow, OutageRow, RecipeRow, WindowState,
};
pub use meter_log::MeterReadout;
pub use motion::Motion;
pub use mw_camera::{
    Actor as CameraActor, ActorKind as CameraActorKind, Scene as CameraScene,
    Volume as CameraVolume,
};
pub use mw_machine::{press_line, Dropped, GridHealth, Haul, PowerClass};
pub use mw_mod_camera::CameraView;
pub use mw_mod_factory::{
    cover_item, inline_item, parse_cover, parse_inline, CoverWant, InlineWant, COVER_PREFIX,
};
pub use mw_mod_factory::{
    faces_item, filter_item, lane_item, list_item, parse_lane, parse_recipe, parse_rule,
    recipe_item, rule_item, switch_item, use_notice_code, use_notice_key, valve_item,
    FILTER_PREFIX, LIST_PREFIX, RULE_PREFIX,
};
pub use mw_mod_plant::{HallView, PortKind as PlantPort};
pub use mw_mod_seaport::{Berth, DockStall, DockView, Voyage, MAX_ROUTE};
pub use mw_mod_storage::PumpedReadout;
pub use pipe_window::PipeWindow;
pub use plan_sheet::{CellState, PlanSheet, DIAGRAM_LIMIT};
pub use plants::is_plant_piece;
pub use ship_mark::{ShipMark, ShipPose};
pub use site_host::{Dismantled, SiteBinding, SiteHost, DOMAIN_PREFIX};
pub use site_press::{SiteCommand, SiteResolver, SITE_SPEC};
pub use state::FactoryState;
pub use tank_window::{TankCell, TankWindow};
pub use tool_use::{tool_use, ToolEffect, CABLE_CUTTER};
pub use use_block::UseHandler;
pub use vacuum::{
    is_vacuum_card, vacuum_samples, VacuumCandidate, VacuumSite, SNAPSHOT_CARD, VACUUM,
    VACUUM_BLOCK,
};
pub use window::FactoryView;
pub use world_pump::WorldAccess;
