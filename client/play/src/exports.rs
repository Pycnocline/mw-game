//! 本包对外的名称，由包根统一转出，外部仍按 `mw_play::名称` 使用。玩法包相关的在 `pack_exports`。

pub use crate::actions::{
    encode_aim, Action, ActionResult, ContainerOp, HandoffKind, InvOp, Reject, ACTIONS_ID,
    BREAK_NO_DROP, BREAK_TO_GROUND, FROM_CURSOR, FROM_HELD, LOCAL_PLAYER,
};
pub use crate::actor_host::ActorHost;
pub use crate::actors::{WANDERER_KIND, WANDERER_SPEC, WANDERER_TILE_BLOCK};
pub use crate::actors_save::{
    decode_actor_names, encode_actor_names, ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN,
};
pub use crate::area_tool::is_area_builder;
pub use crate::base_state::{BaseSnapshot, CHESTS_ID, FURNACES_ID};
pub use crate::blocks::{Hotbar, HOTBAR_NAMES};
pub use crate::booms::Boom;
pub use crate::chests::{Chest, ChestStack, Chests, SharedChest, CHEST_SLOTS};
pub use crate::combat_motion::{
    hurt_intensity, ActorHurtEvent, HURT_FADE_MS, HURT_HOLD_MS, HURT_TINT, HURT_TOTAL_MS,
};
pub use crate::creative::{held_mining_tool, is_weapon};
pub use crate::debug_probe::{unpack_light, LightLevels};
pub use crate::dimension_api::main_dimension_slug;
pub use crate::dimension_travel::{
    parse_dimension_name, Arrival, DimensionRegistry, DimensionTransfer, Landing,
};
pub use crate::doors::{
    break_door_partner, cleanup_orphaned_doors, place_door, toggle_door, DoorIds,
};
pub use crate::dropped::Dropped;
pub use crate::far_terrain::FarTerrain;
pub use crate::furnaces::{
    fuel_burn_ms, Furnace, FurnaceCell, FurnaceStack, FurnaceWrite, Furnaces, SharedFurnace,
    FURNACE_BLOCK, FURNACE_FUEL_SLOT, FURNACE_INPUTS, FURNACE_OUTPUT_SLOT, FURNACE_SLOTS,
};
pub use crate::fx_events::FxEvent;
pub use crate::game::{FrameOutput, LoadingReadiness, OpenRequest, OpenStage, VoxelGame};
pub use crate::hunger::{level_key, level_of, HungerView, EAT_MS};
pub use crate::life::{Death, VitalsView};
pub use crate::load_tickets::LOCAL_TICKET_OWNER;
pub use crate::look_extra::{LookLine, LookProvider, LookTarget};
pub use crate::look_info::LookInfo;
#[cfg(feature = "factory")]
pub use crate::look_remote::is_storage_card;
pub use crate::models::conduit_group;
pub use crate::overlap::FrameTiming;
pub use crate::physics_api::PhysicsProgress;
pub use crate::pick::Pick;
pub use crate::player_host::{PlayerHost, PlayerLoadError};
pub use crate::player_record::{PlayerRecord, PlayerRecordLoad, RecordSource, PLAYER_DOMAIN};
pub use crate::registry_setup::{build_physics_with, default_items, physics_registry};
pub use crate::remote::{decode_server_inventory, RemoteClick, RemoteCmd, Tell};
pub use crate::remote_life::{RemoteActor, RemoteDrop};
pub use crate::saving_meta::SaveNotice;
pub use crate::sculpt::{RemoteSculpt, SculptBrushRequest, SculptRequest};
pub use crate::spaces::{
    Craft, Dash, DashHint, DeckPose, Gauge, RemoteDecks, RingPlan, RingReadout, RingSpinMode,
    SpaceBlockAction, SpaceBlockCue, Stance,
};
pub use crate::survival::{Bindings, Hand, Mode, Survival};
#[cfg(feature = "factory")]
pub use crate::tag_plates::TagPlate;
pub use mw_actions::base::locks as lock_ops;
pub use mw_diet::Intensity;
#[cfg(feature = "factory")]
pub use mw_factory_host::{select_rule, SCRIPT_PREFIX};
pub use mw_mod_containers::Access as LockWindow;
#[cfg(feature = "husbandry")]
pub use mw_mod_husbandry::{HusbandrySnapshot, APIARY_SITES_ID, INDUSTRIAL_BLOCK, WOOD_BLOCK};
pub use mw_runtime::profile::{SimMode, WorldProfile};
pub use mw_runtime::Residency;
pub use mw_runtime::{
    MissingPackPolicy, PackPlan, PackRequirements, RequiredPack, RequirementMismatch, SavedPacks,
    SemVer, SimPool, ThreadBudget, ThreadMode, ENGINE_VERSION, SAVED_PACKS_RECORD_KEY,
};
pub use mw_space_walk::Footing;
pub use mw_vitals::DamageSource;
pub use mw_world::environment::{EnvironmentView, TimeOfDay, WeatherRegistry};
pub use mw_world::{
    LoadTicket, TicketBudget, TicketError, TicketSource, DEFAULT_PLAYER_TICKET_LIMIT,
    DEFAULT_SPAWN_LOAD_RADIUS, DEFAULT_TICKET_VERTICAL_RADIUS, DEFAULT_WORLD_TICKET_LIMIT,
};
pub use mw_worldgen::seed_from_text;
pub use mw_worldgen::vista::{View as VistaView, Vista};
pub use mw_worldgen::FLAT_PRESET;
#[cfg(feature = "factory")]
pub use {
    crate::arrow_use::ARROW_ITEM,
    crate::conduits::{Conduits, LabelerAction},
    crate::containers::Containers,
    crate::expedition::EXPEDITION_PRESET,
    crate::fluid_pipes::FluidPipes,
    crate::frequency::{FrequencyWindow, POUCH},
    crate::hall_print::parse_print,
    crate::labeler_use::{LabelRequest, LABELER_ITEM},
    crate::pipe_cargo::{
        item_color, CartMark, FaceMark, FaceMode, PipeCargo, WorkshopMarks, FACE_STEPS,
    },
    crate::pipes::{FilterError, Pipes},
    crate::production_api::ProductionSnapshot,
    crate::registry_setup::station_book,
    crate::remote::{QuickCmd, QuickReply},
    crate::site_api::goods_name,
    crate::structure_view::{CellState, PlanCell, PlanSheet},
    mw_actions::factory::{decode_bind, BIND_KEY, PROGRAM_KEY},
    mw_factory_host::{
        camera_volume, filter_item, lane_item, list_item, parse_lane, parse_rule, recipe_item,
        rule_item, switch_item, use_notice_key, valve_item, CameraActor, CameraActorKind,
        CameraScene, CameraView, CameraVolume, GeneratorFuel, GeneratorWindow, HallPrint, Industry,
        MachineWindow, MissingRow, PipeWindow, RecipeRow, TankCell, TankWindow, WindowState,
        FILTER_PREFIX, HALL_PRINTS, LIST_PREFIX,
    },
    mw_logistics::tag_look::{TagLook, NAME_MAX},
    mw_mod_structure::kiln_bricks,
    mw_packs::{
        gap_cell, parse_put, parse_station_valve, parse_take, SiteAction, SitePage, SiteValue,
        LAB_TERMINAL_BLOCK, SCRAM_ALL, SWITCH_OFF, SWITCH_ON,
    },
};
#[cfg(feature = "vault")]
pub use {
    crate::vault::{disk_for, order::*, pattern::*, VaultNet},
    crate::vault_api::{VaultFilter, VaultLine},
    crate::vault_cabinet::{CabinetPanel, CabinetSlot},
    crate::vault_craft::{CraftPreview, Pattern},
    crate::vault_disks::{disk_stack, stack_disk, PortUse, RackUse, DISK_ENTRY},
    crate::vault_drive::DriveSlot,
    crate::vault_region::REGION_ENTRY,
    mw_vault_host::DiskUse as VaultDiskUse,
};
