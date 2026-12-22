//! 体素世界里的一局游戏：世界生成、区块流式加载、玩家和方块编辑串成每帧一次的调用。本包不含窗口、输入设备和 GPU。默认启用 `factory` 和 `vault` 玩法包；关闭后仍是可建世界、采集、合成、建造、使用箱子和存读档的纯方块沙盒。

mod access;
mod actions;
mod actor_host;
mod actor_look;
mod actors;
mod actors_api;
mod actors_ops;
mod actors_reg;
mod actors_view;
#[cfg(feature = "factory")]
mod sites_api;
use mw_runtime::actors_save;
mod admin;
#[cfg(feature = "factory")]
mod arrow_use;
#[cfg(feature = "factory")]
mod expedition;
#[cfg(feature = "farm")]
mod farm_watch;
#[cfg(feature = "factory")]
pub use expedition::EXPEDITION_PRESET;
pub use mw_worldgen::vista::{View as VistaView, Vista};
mod base_state;
pub mod bench;
mod blocks;
mod bucket_use;
pub mod build_tool;
mod camera_view;
mod chests;
mod chests_api;
mod chests_convert;
mod chests_drawer;
mod chests_kinds;
mod chests_save;
mod chests_stack;
#[cfg(feature = "factory")]
mod conduits;
mod conduits_api;
mod container_codec;
mod container_edits;
mod container_legacy;
mod container_migration;
#[cfg(feature = "factory")]
mod containers;
#[cfg(feature = "factory")]
mod containers_api;
mod creative;
pub mod crew_api;
mod debug_probe;
pub mod dimension;
mod dimension_api;
pub mod disposal;
mod drawer_use;
#[cfg(feature = "factory")]
mod pipe_cargo;
mod quick_machine;
#[cfg(feature = "factory")]
mod site_api;
#[cfg(feature = "factory")]
pub mod sorter_api;
mod sweep;
#[cfg(feature = "factory")]
mod tank_api;
mod tile_use;
mod tool_use;
#[cfg(feature = "factory")]
mod vacuum;
#[cfg(feature = "factory")]
mod valve_api;
pub mod vehicles;
pub use dimension_api::main_dimension_slug;
#[cfg(feature = "factory")]
pub use mw_mod_structure::kiln_bricks;
#[cfg(feature = "factory")]
pub use pipe_cargo::{item_color, FaceMark, FaceMode, PipeCargo, FACE_STEPS};
mod dimension_clock;
mod dimension_landing;
mod dimension_make;
mod dimension_records;
mod dimension_save;
mod dimension_travel;
mod far_terrain;
pub use dimension_travel::{
    parse_dimension_name, Arrival, DimensionRegistry, DimensionTransfer, Landing,
};
pub mod docks;
mod doors;
mod drop_look;
mod dropped;
mod environment;
#[cfg(feature = "factory")]
mod factory_state;
#[cfg(feature = "factory")]
mod fluid_pipes;
#[cfg(feature = "factory")]
mod frequency;
mod furnaces;
mod furnaces_api;
mod furnaces_save;
mod furnaces_sim;
#[cfg(feature = "factory")]
mod hub_store;
#[cfg(feature = "factory")]
pub use frequency::{FrequencyWindow, POUCH};
#[cfg(feature = "factory")]
pub use structure_view::{CellState, PlanCell, PlanSheet};
pub mod casting;
mod circuit;
mod game;
mod game_budget;
mod game_edit;
mod game_edit_finish;
mod game_interact;
mod game_step;
mod game_stream;
mod hopper;
mod horn;
mod host;
mod hunger;
pub mod i18n;
#[cfg(feature = "factory")]
mod labeler_use;
mod life;
mod life_respawn;
mod life_run;
mod look_extra;
#[cfg(feature = "factory")]
mod look_factory;
mod look_harvest;
mod look_info;
#[cfg(feature = "factory")]
mod look_power;
mod loose;
mod loose_api;
#[cfg(feature = "factory")]
pub mod megabuild;
mod models;
mod openable;
mod output;
mod overlap;
#[cfg(feature = "factory")]
mod plates;
mod puzzle;
mod trinket_effects;
mod utility;
mod works;
pub use overlap::FrameTiming;
pub mod first_line;
mod pack;
mod pack_ctx;
mod pack_dispatch;
mod pack_exports;
mod pack_factory;
mod pack_manifest;
pub mod packs;
mod physics_api;
mod physics_host;
mod pick;
#[cfg(feature = "factory")]
mod pipes;
mod placement;
mod player_host;
mod player_record;
mod production;
mod production_api;
mod production_hooks;
mod registry_setup;
mod remote;
mod remote_life;
mod remote_step;
#[cfg(feature = "factory")]
pub mod stall_marks;
#[cfg(feature = "factory")]
pub mod window_text;
pub use remote::{decode_server_inventory, RemoteClick, RemoteCmd, Tell};
pub use remote_life::{RemoteActor, RemoteDrop};
mod saving;
mod saving_meta;
mod saving_packs;
mod session_save;
mod set_block;
mod step_times;
#[cfg(feature = "factory")]
mod structure_view;
mod survival;
#[cfg(feature = "factory")]
mod tanks;
#[cfg(feature = "vault")]
mod vault;
#[cfg(feature = "vault")]
mod vault_api;
#[cfg(feature = "vault")]
mod vault_cabinet;
#[cfg(feature = "vault")]
mod vault_craft;
#[cfg(feature = "vault")]
mod vault_disks;
#[cfg(feature = "vault")]
mod vault_drive;
#[cfg(feature = "vault")]
mod vault_online;
#[cfg(feature = "vault")]
mod vault_region;
#[cfg(feature = "vault")]
mod vault_tools;
mod view_distance;
mod water_tone;
#[cfg(all(test, feature = "factory"))]
mod wells;
mod world_feed;
pub use actions::{
    encode_aim, Action, ActionResult, ContainerOp, HandoffKind, InvOp, Reject, ACTIONS_ID,
    BREAK_NO_DROP, BREAK_TO_GROUND, FROM_CURSOR, FROM_HELD, LOCAL_PLAYER,
};
pub use actor_host::ActorHost;
pub use actors::{WANDERER_KIND, WANDERER_SPEC, WANDERER_TILE_BLOCK};
pub use actors_save::{
    decode_actor_names, encode_actor_names, ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN,
};
#[cfg(feature = "factory")]
pub use arrow_use::ARROW_ITEM;
pub use base_state::{BaseSnapshot, CHESTS_ID, FURNACES_ID};
pub use blocks::{Hotbar, HOTBAR_NAMES};
pub use chests::{Chest, ChestStack, Chests, SharedChest, CHEST_SLOTS};
#[cfg(feature = "factory")]
pub use conduits::{Conduits, LabelerAction};
#[cfg(feature = "factory")]
pub use containers::Containers;
pub use creative::{held_mining_tool, is_weapon};
pub use debug_probe::{unpack_light, LightLevels};
pub use doors::{break_door_partner, cleanup_orphaned_doors, place_door, toggle_door, DoorIds};
pub use dropped::Dropped;
pub use far_terrain::FarTerrain;
#[cfg(feature = "factory")]
pub use fluid_pipes::FluidPipes;
pub use furnaces::{
    fuel_burn_ms, Furnace, FurnaceCell, FurnaceStack, FurnaceWrite, Furnaces, SharedFurnace,
    FURNACE_BLOCK, FURNACE_FUEL_SLOT, FURNACE_INPUTS, FURNACE_OUTPUT_SLOT, FURNACE_SLOTS,
};
pub use game::{FrameOutput, VoxelGame};
pub use hunger::{level_key, level_of, HungerView, EAT_MS};
#[cfg(feature = "factory")]
pub use labeler_use::{LabelRequest, LABELER_ITEM};
pub use life::{Death, VitalsView};
pub use look_extra::{LookLine, LookProvider, LookTarget};
pub use look_info::LookInfo;
pub use models::conduit_group;
pub use mw_actions::base::locks as lock_ops;
#[cfg(feature = "factory")]
pub use mw_actions::factory::{decode_bind, BIND_KEY, PROGRAM_KEY};
pub use mw_diet::Intensity;
#[cfg(feature = "factory")]
pub use mw_factory_host::{
    filter_item, list_item, parse_rule, recipe_item, rule_item, use_notice_key, valve_item,
    GeneratorFuel, GeneratorWindow, Industry, MachineWindow, MissingRow, PipeWindow, RecipeRow,
    TankCell, TankWindow, WindowState, FILTER_PREFIX, LIST_PREFIX,
};
#[cfg(feature = "factory")]
pub use mw_logistics::tag_look::{TagLook, NAME_MAX};
pub use mw_mod_containers::Access as LockWindow;
#[cfg(feature = "husbandry")]
pub use mw_mod_husbandry::{HusbandrySnapshot, APIARY_SITES_ID, INDUSTRIAL_BLOCK, WOOD_BLOCK};
#[cfg(feature = "factory")]
pub use mw_packs::{parse_put, parse_take, SiteAction, SitePage, SiteValue, LAB_TERMINAL_BLOCK};
pub use mw_runtime::profile::{SimMode, WorldProfile};
pub use mw_runtime::{
    MissingPackPolicy, PackPlan, PackRequirements, RequiredPack, RequirementMismatch, SavedPacks,
    SemVer, SimPool, ThreadBudget, ThreadMode, ENGINE_VERSION, SAVED_PACKS_RECORD_KEY,
};
pub use mw_vitals::DamageSource;
pub use mw_world::environment::{EnvironmentView, TimeOfDay, WeatherRegistry};
pub use mw_worldgen::seed_from_text;
pub use pack_exports::*;
pub use physics_api::PhysicsProgress;
pub use pick::Pick;
#[cfg(feature = "factory")]
pub use pipes::{FilterError, Pipes};
pub use player_host::{PlayerHost, PlayerLoadError};
pub use player_record::{PlayerRecord, PlayerRecordLoad, RecordSource, PLAYER_DOMAIN};
#[cfg(feature = "factory")]
pub use production_api::ProductionSnapshot;
pub use registry_setup::default_items;
#[cfg(feature = "factory")]
pub use registry_setup::station_book;
pub use saving_meta::SaveNotice;
pub use survival::{Bindings, Hand, Mode, Survival};
#[cfg(feature = "vault")]
pub use vault::{disk_for, order::*, pattern::*, VaultNet};
#[cfg(feature = "vault")]
pub use vault_api::{VaultFilter, VaultLine};
#[cfg(feature = "vault")]
pub use vault_cabinet::{CabinetPanel, CabinetSlot};
#[cfg(feature = "vault")]
pub use vault_craft::{CraftPreview, Pattern};
#[cfg(feature = "vault")]
pub use vault_disks::{disk_stack, stack_disk, PortUse, RackUse, DISK_ENTRY};
#[cfg(feature = "vault")]
pub use vault_drive::DriveSlot;
#[cfg(feature = "vault")]
pub use vault_region::REGION_ENTRY;
