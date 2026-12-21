//! 体素世界里的一局游戏：世界生成、区块流式加载、玩家和方块编辑串成每帧一次的调用。
//!
//! 本包不含窗口、输入设备和 GPU。默认启用 `factory` 和 `vault` 玩法包；关闭后仍是
//! 可建世界、采集、合成、建造、使用箱子和存读档的纯方块沙盒。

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
mod base_state;
pub mod bench;
mod blocks;
mod bucket_use;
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
mod debug_probe;
pub mod dimension;
mod dimension_api;
pub mod disposal;
mod drawer_use;
#[cfg(feature = "factory")]
mod pipe_cargo;
#[cfg(feature = "factory")]
mod site_api;
#[cfg(feature = "factory")]
mod sorter_api;
#[cfg(feature = "factory")]
mod tank_api;
#[cfg(feature = "factory")]
mod vacuum;
#[cfg(feature = "factory")]
mod valve_api;
pub use dimension_api::main_dimension_slug;
#[cfg(feature = "factory")]
pub use mw_mod_structure::kiln_bricks;
#[cfg(feature = "factory")]
pub use pipe_cargo::{item_color, PipeCargo};
mod dimension_clock;
mod dimension_landing;
mod dimension_make;
mod dimension_records;
mod dimension_save;
mod dimension_travel;
pub use dimension_travel::{
    parse_dimension_name, Arrival, DimensionRegistry, DimensionTransfer, Landing,
};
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
mod game;
mod game_budget;
mod game_edit;
mod game_edit_finish;
mod game_interact;
mod game_step;
mod game_stream;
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
mod models;
mod openable;
mod output;
mod overlap;
#[cfg(feature = "factory")]
mod plates;
mod puzzle;
mod trinket_effects;
mod utility;
pub use overlap::FrameTiming;
pub mod first_line;
mod pack;
mod pack_ctx;
mod pack_dispatch;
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
mod survival;
#[cfg(feature = "factory")]
mod tanks;
#[cfg(feature = "vault")]
mod vault;
#[cfg(feature = "vault")]
mod vault_api;
#[cfg(feature = "vault")]
mod vault_craft;
#[cfg(feature = "vault")]
mod vault_disks;
#[cfg(feature = "vault")]
mod vault_drive;
#[cfg(feature = "vault")]
mod vault_region;
#[cfg(feature = "vault")]
mod vault_tools;
mod view_distance;
#[cfg(all(test, feature = "factory"))]
mod wells;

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
#[cfg(feature = "factory")]
pub use fluid_pipes::FluidPipes;
pub use furnaces::{
    fuel_burn_ms, Furnace, FurnaceStack, Furnaces, SharedFurnace, FURNACE_BLOCK, FURNACE_FUEL_SLOT,
    FURNACE_INPUTS, FURNACE_OUTPUT_SLOT, FURNACE_SLOTS,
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
    filter_item, list_item, recipe_item, use_notice_key, valve_item, GeneratorFuel,
    GeneratorWindow, Industry, MachineWindow, MissingRow, PipeWindow, RecipeRow, TankCell,
    TankWindow, WindowState, FILTER_PREFIX, LIST_PREFIX,
};
/// 管线标签名称的最大长度，界面据此限制输入。
#[cfg(feature = "factory")]
pub use mw_logistics::tag_look::{TagLook, NAME_MAX};
pub use mw_mod_containers::Access as LockWindow;
#[cfg(feature = "husbandry")]
pub use mw_mod_husbandry::{HusbandrySnapshot, APIARY_SITES_ID, INDUSTRIAL_BLOCK, WOOD_BLOCK};
#[cfg(feature = "factory")]
pub use mw_packs::{SiteAction, SitePage, SiteValue, LAB_TERMINAL_BLOCK};
pub use mw_runtime::profile::{SimMode, WorldProfile};
pub use mw_runtime::{
    MissingPackPolicy, PackPlan, PackRequirements, RequiredPack, RequirementMismatch, SavedPacks,
    SemVer, SimPool, ThreadBudget, ThreadMode, ENGINE_VERSION, SAVED_PACKS_RECORD_KEY,
};
pub use mw_vitals::DamageSource;
pub use mw_world::environment::{EnvironmentView, TimeOfDay, WeatherRegistry};
pub use mw_worldgen::seed_from_text;
pub use pack::{ActorTypeReg, GameplayPack, PackConfig, PACKS_ID};
pub use pack_ctx::{InteractionOutcome, PackContext, PackEvent};
pub use pack_factory::{PackCtorFn, PackFactory};
#[cfg(feature = "combat")]
pub use pack_manifest::COMBAT_MANIFEST;
#[cfg(feature = "farm")]
pub use pack_manifest::FARM_MANIFEST;
#[cfg(feature = "husbandry")]
pub use pack_manifest::HUSBANDRY_MANIFEST;
pub use pack_manifest::{
    pack_config_from_requirements, pack_config_from_saved, pack_manifests_for,
    read_saved_pack_config, resolve_pack_plan,
};
#[cfg(feature = "combat")]
pub use packs::{
    combat_pack, economy_pack, CombatPack, EconomyPack, BONE_ITEM, COMBAT_PACK_ID,
    COMBAT_STATE_DOMAIN, ECONOMY_PACK_ID, IRON_SWORD, MOB_WANDERER_KIND, WOODEN_SWORD,
};
#[cfg(feature = "farm")]
pub use packs::{
    farm_pack, FarmPack, CROP_STAGE_BLOCKS, FARMLAND_BLOCK, FARM_PACK_ID, FARM_PLOTS_DOMAIN,
    PRODUCE_WHEAT, SEED_WHEAT, WOODEN_HOE,
};
#[cfg(feature = "husbandry")]
pub use packs::{
    husbandry_pack, HusbandryPack, ANIMAL_DAIRY_KIND, ANIMAL_FOWL_KIND, EGG_ITEM, FODDER_ITEM,
    HUSBANDRY_DOMAIN, HUSBANDRY_PACK_ID, MILK_ITEM, PEN_FENCE_BLOCK, TROUGH_BLOCK,
};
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
#[cfg(feature = "factory")]
pub use tank_api::fluid_label;
#[cfg(feature = "factory")]
pub use tanks::{Cell, Tanks, COLUMN_MAX};
#[cfg(feature = "vault")]
pub use vault::{disk_for, VaultNet};
#[cfg(feature = "vault")]
pub use vault_api::{VaultFilter, VaultLine};
#[cfg(feature = "vault")]
pub use vault_craft::{CraftPreview, Pattern};
#[cfg(feature = "vault")]
pub use vault_disks::{disk_stack, stack_disk, RackUse, DISK_ENTRY};
#[cfg(feature = "vault")]
pub use vault_drive::DriveSlot;
#[cfg(feature = "vault")]
pub use vault_region::REGION_ENTRY;
