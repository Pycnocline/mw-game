//! 实时权威服务端内核、幂等命令协议与无图形客户端连接库。
#![deny(missing_docs)]
pub(crate) const INTEREST_REQUEST: &[u8; 4] = b"MWI1";
mod act_terrain;
mod act_views;
mod act_window;
mod block_table;
mod boundary;
mod boundary_bg;
mod boundary_dims;
mod cargo_query;
mod cart_codec;
mod chat;
mod chat_hub;
mod chest_query;
mod chests;
mod chests_furnace;
mod chests_legacy;
mod chests_migrate;
mod chests_view;
mod circuit;
mod circuit_chip;
#[cfg(test)]
mod circuit_tests;
mod client;
mod client_batch;
mod client_cargo;
mod client_chat;
mod client_chest;
mod client_death;
mod client_decks;
mod client_factory;
mod client_motion;
mod client_vault;
mod client_vehicle;
mod clock;
mod cmd_names;
mod combat;
mod command;
mod command_codec;
mod command_craft;
#[cfg(test)]
mod command_craft_tests;
mod command_deck;
mod command_enchant;
mod command_enchant_codec;
#[cfg(test)]
mod command_enchant_tests;
mod command_factory;
mod command_intent;
mod command_life;
#[cfg(test)]
mod command_life_tests;
mod command_receipt;
mod command_target;
#[cfg(test)]
mod command_tests;
mod command_village;
mod core_sample;
mod cut_codec;
mod death;
mod death_armor;
#[cfg(test)]
mod death_armor_tests;
mod death_commit;
mod death_query;
mod death_scatter;
mod death_site;
mod decks;
mod decks_query;
mod diet;
mod diet_io;
mod dim_route;
mod dim_switch;
mod dispatch;
mod dock_codec;
mod docks;
mod drop_field;
mod drop_replay;
mod drop_space;
#[cfg(test)]
mod drop_space_accel_tests;
mod drop_space_exit;
#[cfg(test)]
mod drop_space_exit_tests;
#[cfg(test)]
mod drop_space_ring_tests;
#[cfg(test)]
mod drop_space_tests;
mod economy;
mod exec;
mod exec_act;
mod exec_act_commit;
mod exec_attack;
mod exec_blocks;
mod exec_cheats;
mod exec_craft;
#[cfg(test)]
mod exec_craft_xp_tests;
mod exec_crew;
mod exec_deck;
mod exec_deck_drops;
mod exec_deck_ring;
mod exec_deck_sight;
mod exec_enchant;
mod exec_factory;
mod exec_fleet;
mod exec_intent;
mod exec_inv;
mod exec_kill;
mod exec_life;
mod exec_place;
mod exec_pocket;
mod exec_respawn;
mod exec_srv;
mod exec_throw;
mod exec_upgrade;
mod exec_vault;
mod exec_vault_boxes;
mod exec_vehicle;
mod exec_village;
mod exec_xp;
mod face_codec;
mod factory;
mod factory_look;
mod factory_query;
mod factory_step;
mod farm;
mod fishing;
mod forces;
mod frontier_loot;
mod frontier_villages;
mod gate;
mod grants;
mod grants_policy;
mod hamlets;
mod hand_use;
mod handoff;
#[cfg(test)]
mod handoff_beat_tests;
mod handoff_hook;
mod handoff_replay;
mod handoff_replay_world;
mod handoff_rev;
mod handshake;
mod hopper;
mod host_write;
mod husbandry;
mod inv_query;
mod label_codec;
mod land;
mod life_env;
mod life_plan;
mod life_sleep;
mod life_tick;
#[cfg(test)]
mod life_tick_tests;
mod line_join;
mod mob_hits;
#[cfg(test)]
mod mob_hits_tests;
mod motion_query;
mod new_world;
pub(crate) mod news;
mod pack_wire;
mod packs;
mod players;
mod players_io;
mod sculpt;
mod ship_codec;
mod treasure;
mod vault_query;
mod vault_reach;
mod vehicle_query;
pub use mw_circuit::ChipSource;
pub use players_io::{enable_player_db, load_saved_player, stage_saved_player};
mod accounts;
mod area;
mod backup;
mod bell;
mod claims;
mod policy;
mod policy_log;
mod pool;
mod presence;
mod publish;
pub use mw_wire::{
    Aboard, FrameStamp, HeldList, LiftDir, MotionMode, MotionState, MoveMeta, PathStep, PlayerMove,
    PlayerPath, PlayerPose, Presence, VisiblePlayer, MAX_PATH_STEPS, MAX_REL_SPEED,
    MAX_STEP_AGE_MS,
};
pub use presence::MoveRejectCounts;
pub(crate) use presence::PRESENCE_REQUEST;
mod load_tickets;
#[cfg(test)]
mod load_tickets_tests;
mod queue;
mod recovery;
mod respond;
mod roster;
mod ruin_sense;
mod service;
mod spawn;
mod srv_cmd;
mod srv_cmd_admin;
mod srv_cmd_forceload;
mod srv_cmd_parse;
mod state;
mod terrain;
mod tick;
mod tool_use;
mod vault_tools;
mod vitals;
mod vitals_io;
mod voyage;
mod voyage_freight;
mod voyage_ledger;
mod waypoints;
mod web_exec;
mod web_orders;
mod web_snapshot;
mod web_step;
mod wildlife;
mod writers;

pub use accounts::BUILD;
pub(crate) use accounts::{ACCOUNT_REQUEST, BUILD_REQUEST};
pub(crate) use cargo_query::CARGO_REQUEST;
pub use cargo_query::{decode_marks, encode_marks, MAX_MARKS};
pub use cart_codec::{decode_carts, encode_carts, MAX_CARTS};
pub use chat::{
    validate_chat_text, ChatBatch, ChatKind, ChatMessage, ChatSendAck, MAX_CHAT_BYTES,
    MAX_CHAT_HISTORY, MAX_CHAT_POLL,
};
pub(crate) use chat::{CHAT_POLL_REQUEST, CHAT_SEND_REQUEST};
pub(crate) use chest_query::CHEST_REQUEST;
pub use chest_query::{ChestSnapshot, MAX_CHEST_BYTES};
pub use client::LiveClient;
pub use client_motion::MotionClient;
pub use client_vehicle::VehicleClient;
pub(crate) use command::CMD_REQUEST;
pub use command::{AuthorityCommand, CommandReceipt, LOOK_NONE};
pub use command_enchant::EnchantCmd;
pub(crate) use death_query::DEATH_REQUEST;
pub use death_query::{DeathNotice, DEATH_NOTICE_LEN};
pub(crate) use decks_query::DECKS_REQUEST;
pub use decks_query::{DeckChange, DeckList, DeckPatch, DeckRing, MAX_DECK_BYTES};
pub use face_codec::{decode_faces, encode_faces, MAX_FACES};
pub use factory_query::MachineSnapshot;
pub(crate) use factory_query::FACTORY_REQUEST;
pub use grants::{
    hash_ticket, AuthorityGrants, CommandPerm, TicketDigest, DEFAULT_SIM_DISTANCE, DEFAULT_VIEW,
    MAX_VIEW, OWNER,
};
pub use handshake::HandshakeReply;
pub(crate) use handshake::REQUIREMENTS_REQUEST;
pub use inv_query::InvSnapshot;
pub(crate) use inv_query::INV_REQUEST;
pub use land::FarLand;
pub use motion_query::MAX_MOTIONS;
pub(crate) use motion_query::MOTION_REQUEST;
/// 账号认证接口与文件实现，供开服程序与客户端组装。
pub use mw_accounts::{self as accounts_api};
pub use mw_crew::Order as CrewOrder;
pub use mw_factory_host::{CargoMark, CartMark, FaceMark, Motion, WorkshopMarks};
pub use mw_fleet::{
    DeckEdit, HelmAsk, HelmTell, VehicleAsk, VehicleBlocks, VehicleFrame, VehicleView,
};
pub use mw_mod_vitals::DamageSource as DeathCause;
pub use mw_runtime::{
    PackManifest, PackRequirements, RequiredPack, RequirementMismatch, SemVer, ENGINE_VERSION,
};
pub use mw_vault_host::{
    Carried, DraftNames, GearOp, Named as RemoteNamed, PlanAsk, RemoteCabinet, RemoteCard,
    RemoteDisk, RemoteLine, RemoteOrder, RemotePage, RemotePlan, RemoteProvider, TerminalView,
    VaultOp, MAX_MOVE_QTY, MAX_ORDER_QTY, VAULT_CURSOR,
};
pub use new_world::create_world;
pub use news::{News, Seen};
pub use pack_wire::physics_registry as pack_physics_registry;
pub use policy::{validate_display_name, BlastAccess, MAX_DISPLAY_NAME_BYTES};
pub use recovery::{CommandOutcome, Spawn};
pub(crate) use recovery::{QUERY_REQUEST, SPAWN_REQUEST};
pub(crate) use roster::ROSTER_REQUEST;
pub use roster::{RosterSnapshot, MAX_ROSTER_PLAYERS};
pub use service::{AuthorityConfig, AuthorityService};
pub use ship_codec::{decode_ships, encode_ships, MAX_SHIPS};
pub(crate) use srv_cmd::SERVER_CMD_REQUEST;
pub use srv_cmd::{
    ServerCommand, ServerCommandOutcome, ServerCommandReceipt, ServerTimeOp, MAX_SERVER_CMD_LEN,
};
pub use srv_cmd_admin::WhitelistOp;
pub use srv_cmd_forceload::{ForceloadCmd, ForceloadRemove};
pub use terrain::{TerrainModule, TerrainSnapshot, TerrainSystem, TERRAIN_ID};
pub use vault_query::VaultSnapshot;
pub(crate) use vault_query::VAULT_REQUEST;
pub use vehicle_query::VEHICLE_RANGE;
pub(crate) use vehicle_query::{helm::HELM_REQUEST, VEHICLE_REQUEST};
pub(crate) use wildlife::REQUEST as WILDLIFE_REQUEST;
pub use wildlife::{WildActor, WildlifeClient, WildlifeLimits, WildlifeView};
