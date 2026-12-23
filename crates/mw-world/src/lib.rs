//! 体素世界核心：方块注册、区块存储、加载规划、变更事件和网格数据。
//!
//! 职责：登记方块与流体、存储和编辑区块、规划区块加载与卸载、重力与支撑等方块规则、
//! 光照传播，以及把区块变成纯顶点数据。
//! 不做：地形生成（由 [`ChunkSource`] 的实现提供）、图形绘制与显卡资源（渲染器消费
//! [`ChunkMesh`]）、玩家与玩法规则，以及存档文件的读写（这里只做字节编码）。
//! 依赖边界：本包的 Cargo.toml 不声明任何依赖，不依赖图形、窗口或运行框架库，
//! 也不依赖其他项目包。
//!
//! 地形生成、渲染、玩家和玩法包都通过下面的小接口接入：
//! - [`BlockRegistry`]：按编号查询方块属性。
//! - [`BlockAccess`]：只读查询世界中的方块。
//! - [`ChunkSource`]：按区块坐标提供初始内容（地形生成实现它）。
//! - [`ChunkMesher`]：把区块变成纯顶点数据（渲染器消费它）。
#![warn(missing_docs)]

mod annex;
pub mod block;
pub mod body;
pub mod boxlist;
mod bulk_edit;
mod bushy;
pub mod chunk;
mod chunk_ask;
mod chunk_map;
pub mod coords;
mod cover;
mod cross_mesh;
mod cull;
pub mod dwell;
pub mod environment;
pub mod face;
mod face_buf;
pub mod finish;
mod flame_mesh;
pub mod fluid;
pub mod fluid_def;
pub mod fluid_mesh;
pub mod fluid_sim;
pub mod glow;
pub mod gravity;
pub mod greedy;
pub mod hull;
pub mod light;
mod light_rows;
mod links;
pub mod load_tickets;
mod load_tickets_codec;
pub mod loader;
pub mod lod;
mod lod_face;
mod lod_lid;
mod lod_light;
mod lod_liquid;
mod lod_near;
mod lod_surface;
mod lod_thin;
mod lod_trunk;
pub mod lod_view;
mod lod_votes;
mod look;
mod memory;
pub mod mesh;
pub mod model;
mod model_frame;
mod model_ghost;
mod model_sync;
pub mod mount;
pub mod names;
pub mod parts;
mod petals;
mod placement_code;
mod precipitation;
mod registry_edit;
mod rows;
pub mod selection;
mod shade;
pub mod shape_mesh;
pub mod sim_range;
mod snowfall;
pub mod special;
pub mod spectacle;
mod stair_boxes;
pub mod state;
mod state_info;
pub mod support;
mod textures;
pub mod tilt;
pub mod tint;
pub mod tool;
pub mod walk;
mod water_tones;
pub mod world;
mod world_event;
mod world_light;
mod world_share;

pub use block::{BlockDef, BlockId, BlockRegistry, Registry, AIR, UNBREAKABLE, WHITE};
pub use body::Body;
pub use chunk::Chunk;
pub use chunk_ask::{chunk_may_have, chunk_slab};
pub use chunk_map::PosMap;
pub use coords::{
    clamp_horizontal_f32, coord, coord3, delta, delta3, floor_to_coord, from_i64, hash_bits,
    in_horizontal_bounds, in_horizontal_bounds_f64, pos_in_horizontal_f32, put_coord, put_pos,
    take_coord, take_pos, BlockPos, ChunkPos, Coord, Face, LocalPos, CHUNK_SIZE, CHUNK_VOLUME,
    HORIZONTAL_LIMIT, HORIZONTAL_LIMIT_F32, WIDE, WORLD_LIMIT,
};
pub use dwell::{DwellTracker, DEFAULT_DWELL_MS, DWELL_MAX_ENTRIES, DWELL_RADIUS};
pub use finish::{BlockFinish, Cover, Joins, MeshDetail, Petals, Tall};
pub use fluid::{
    drift, flow_vector, fluid_at, level_height, submerged_in, surface_y, FASTEST_DRIFT,
    SOURCE_HEIGHT,
};
pub use fluid_def::{FluidClass, FluidContact, FluidInfo, FluidKindDef, FluidSpec};
pub use fluid_sim::FluidSim;
pub use gravity::{Fall, Gravity};
pub use greedy::GreedyMesher;
pub use hull::{Hull, HullCell};
pub use light::{
    apply_region, compute_region, estimate_open, estimate_sky, FloodLight, LightEngine, PlainLight,
    RegionLight,
};
pub use light_rows::LightRows;
pub use links::ChunkCuts;
pub use load_tickets::{
    LoadTicket, LoadTickets, TicketBudget, TicketError, TicketSource, DEFAULT_PLAYER_TICKET_LIMIT,
    DEFAULT_SPAWN_LOAD_RADIUS, DEFAULT_TICKET_VERTICAL_RADIUS, DEFAULT_WORLD_TICKET_LIMIT,
    LOAD_TICKETS_DOMAIN, LOAD_TICKETS_VERSION, MAX_TICKET_RADIUS,
};
pub use loader::{ChunkLoader, ChunkSource, LoadPlan};
pub use lod::LodMesher;
pub use lod_view::CoarseView;
pub use memory::WorldMemory;
pub use mesh::{
    ChunkMesh, ChunkMesher, FaceCullMesher, MeshData, Vertex, FLAG_CARD, FLAG_EMISSIVE, FLAG_FLAME,
    FLAG_INNER_LEAF, FLAG_LIQUID_SURFACE, FLAG_WAVING, WATER_TONE_SHIFT,
};
pub use mount::support_face;
pub use names::{IdRemap, NameTable};
pub use parts::{connection_mask, parts_boxes, rotate_arm, Arms, PartBox, PartsShape};
pub use placement_code::{placed_variant, LOOK_NONE};
pub use precipitation::{Precipitation, PrecipitationAt, SNOW_LINE_Y};
pub use selection::{hull_sight, outline_groups, selection_boxes, sight_boxes};
pub use sim_range::SimRange;
pub use snowfall::{snow_steps, snowfall, snowmelt, SNOW_LAYER, SNOW_STEP_MS};
pub use state::{
    merge_slab, placement_index, stack_states, Aabb, Placement, Shape, StateInfo, StateKind, UNITS,
};
pub use support::{can_stand, Broke, Support};
pub use textures::{TextureLayout, TextureSlots};
pub use tilt::Tilt;
pub use tint::TintField;
pub use tool::*;
pub use water_tones::{column_precipitation, set_column_climate, water_tone_at, WaterTones};
pub use world::{BlockAccess, Light, LightData, World, WorldEvent};
pub use world_share::SharedChunk;
